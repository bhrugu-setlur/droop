# Five-cell progress log

This is the `STATUS.md` of branch `cell-current-fast-calibration`, kept word for word when
the branch was merged into `main` on November 10, 2026. Newest entries are near the top; older
sections follow. Links are relative to the repository root. The current state is in
[STATUS.md](STATUS.md).

---

# Droop status

## Outer-twelfths native route: October 22, 2026

- Commit `d48c9d9a7`: new contract kind for the fresh set, read-only
  `prepare-acceptance54-outer-twelfths`, launch picks the set from the
  contract format, separate single-use catalogue marker (quarter markers
  untouched), both consumed labels refused, admission accepts the new
  policy, supervisor admits only this contract.
- Read-only preparation on the real candidate and predictions reproduced deck
  index `566af585` and prediction index `0e511e5e`
  (`target/outer-twelfths-preflight-20261022`).
- `tools/check full` passed: 1,366 Rust tests / 33 ignored, 64 Python tests,
  formatting, whitespace. Independent review (GPT-6.1-Sol, extra-high): pass,
  no findings.
- Storage (user-approved October 22): removed attempt 53's 13,020 raw traces
  from all three copies (archive, preparation, build scratch; 39,060 files),
  after checking every copy against the archive seal. Manifest:
  `raw-removal-manifest.json` in the r2-53 archive; records in
  `target/project-space-cleanup-20261022-attempt53-raw` (`cell-current-inputs`
  checkout). No non-raw file was removed. Freed 68.3 GiB; free space is now
  about 142.2 GB against the 134.8 GB floor (about 7 GB margin).
- Prepared the fresh run (October 22): sparse clean build worktree
  `native-outer-twelfths-acceptance-build` at `d48c9d9a7`, executable
  `60b9df0b`, build inputs `a2c578c0`. Bundle, contract
  `abf3d2d9601083b9aba27d546417fa963d1e7af41f241073a5544b030f0ca489`, label
  `acceptance-20261022-r2-full54-outer-twelfths-1`. Read-only plan check and
  supervisor static check passed (142.45 GB free). Code/security review
  `76028723` and contract checkpoint `ba31ffb9` (GPT-6.1-Sol): pass. Records:
  `target/native-acceptance54-outer-twelfths-preparation-20261022-r1` in the
  `cell-current-inputs` checkout. Launch job written, not loaded.
- User approved the exact run ("yes", app position 305, October 23 00:52
  UTC). Grant `774a88ff` published (10 new records; 24 existing unchanged).
  Launched via launchd at about 00:55 UTC October 23 with 6.6 GB above the
  floor. Authorization passed: contract `.started` and the outer-twelfths
  catalogue marker were written; quarter-point markers unchanged.
- Stopped INVALID at 00:57:33 UTC, about 2 minutes in (runner exit 2;
  supervisor completed normally). 4 requests failed, 3,020 not run, all 336
  conditions invalid; no comparison was computed. First stopping error,
  preserved in order: "bounded acceptance repository identity probe failed"
  (the git HEAD/status check before using a native result), at 20:57:03 EDT,
  4 s after T3 Code wrote checkpoint commit `6d0b859bb` to the shared
  repository. Correlation only; the same probes now run in 0.03 s with no
  error output. The probe error does not say whether it timed out, exited
  non-zero or wrote to stderr. Two raw traces exist (calls 0 and 3).
- The outer-twelfths catalogue marker and contract `.started` marker are set,
  so this set is consumed. No retry, resume, cleanup or promotion occurred.
  Record: `terminal-status-observation-20261023.json` in the preparation.
- User chose one fixed infrastructure recovery of this set ("ok proceed",
  app position 386). Commit `6be6ff33f` adds that recovery (record fixture
  pins the stopped contract, completion, ordered errors and a 1,491-file
  evidence index), names probe failure causes, and reads long marker names
  safely. `tools/check full` passed (1,369 Rust / 33 ignored, 64 Python).
- Recovery prepared: standalone shallow sparse clone
  `native-outer-twelfths-recovery-build` (own .git, origin disconnected),
  executable `1d30718c`, contract
  `43f93fbc348243416f390fab3565b28b6378d6a3d2ae0e2cf3295e27954e1642`, label
  `acceptance-20261023-r2-full54-outer-twelfths-recovery-1`. Plan and
  supervisor checks passed. Code review `dd06df5b` and contract checkpoint
  `d50a3f7b`: pass. Records:
  `target/native-acceptance54-outer-twelfths-recovery-preparation-20261023-r1`.
  The 17 GB debug cache in this worktree was removed for space (149.3 GB
  free); do not rebuild it until the run ends.
- User approved the exact recovery run ("yes", position 524, 03:05 UTC
  October 23). Grant `97b6a253` (11 new records; 36 existing unchanged).
  Launched via launchd about 03:07 UTC with 14.4 GB above the floor.
  Authorization passed: contract `.started` and the outer-twelfths recovery
  catalogue marker written; all prior markers unchanged. At 03:12 UTC, 36
  native calls had completed and 149 identity probes had passed.
- Recovery stopped INVALID at 04:18 UTC October 23 after 1 h 12 min (runner
  exit 2; supervisor normal). 305 requests returned, 2,716 not run. First
  stopping error: "ordinal 304: could not signal native process group 14827:
  permission denied; refusing unsafe PID fallback" (a process-cleanup
  failure, not the git probe; later probe errors are cancellations).
- Automatic case results, pending independent evidence review: events 0-8
  completed 33 conditions, 16 pass and 17 fail the model comparison (shape
  13, averaged current 4, final endpoint 4, energy 3; worst about 5x its
  allowance). 303 conditions invalid because not run. Since every condition
  must pass, candidate54 cannot pass this held-out set if these failures
  hold. `accepted_library_updated` false. Record:
  `terminal-status-observation-20261023.json` in the recovery preparation.
- Model-improvement experiment (calibration-only, commit `29ae82ef0`,
  `docs/development/outer-cell-interpolation-experiment.md`): log-coordinate
  blend weights do not help (outer checks 1,387 to 1,255 of 2,016). Misses
  concentrate at low slew (74/336), low load (274/336) and unsettled
  heavy-load final currents (40/336). The user approved the direction:
  uneven grid concentrated at fast slew and light load, longer heavy-load
  window, calibration-only pilot first. Plan and pilot spec:
  `docs/development/uneven-grid-design.md`. User approved continuing.
  Done: macOS process-group EPERM fix (`7925d5d04`, real-process test).
  Done: pilot case kinds, fixed 145-condition list and derived pilot profile
  (`ab7cff84f`; pilot decks at the grid corner equal calibration decks apart
  from the window); pilot route `probe-uneven-grid-pilot` with contract,
  1,305-request matrix (795 distinct decks), limits and admission; every other
  route refuses a pilot profile. Code review round 1 found three blocking
  gaps (pilot proof paths, pilot refinement, parser cap), fixed with tests in
  `dd03764b7`; round 2 approved with no findings.
- Pilot prepared (October 23): standalone build
  `native-uneven-grid-pilot-build` at `dd03764b7`, executable `6dbd6af5`;
  version-2 review record binding the pilot profile identity `ebbe9740`;
  fresh upstream check unchanged; read-only preflight passed; unloaded
  launchd job. Records: `target/uneven-grid-pilot-preparation-20261023-r1`.
  Measurement checkpoint approved; user approved the exact run ("yes").
- Pilot `uneven-grid-pilot-20261023-r2-1` ran 15:39-15:45 UTC October 23 and
  stopped PILOT_BLOCKED (process exit 0): 30 calls launched, 28 returned,
  1 condition validated (event 1 grid corner, all nine requests, proving the
  review fixes end to end). First failure: event 1 pilot switching at
  56.6 ps / 0.5 fF, level 0, exceeded the 120 s call limit; its last progress
  mark was 18.77 ns, just before the input switches; the same point took 26 s
  and 40 s at levels 1 and 2. Typical calls took 10-48 s. Likely a solver
  stall at a new coordinate (itl4 1,000,000 lets a non-converging time point
  spin). The label is consumed; no retry. Record:
  `terminal-observation.json` in the pilot preparation.
- User chose (October 23): rerun under a new label, 10 minutes per call,
  record failures and continue, no retries. Implemented in `b0d2401a5` and
  `ab905b307`: label `uneven-grid-pilot-20261023-r2-2`, contract `437063cf`,
  600 s per call, 12 h total; a contained timeout (only after its failure
  record is retained) or numerical failure is recorded, repeats of a failed
  deck are recorded without a launch, new outcome
  `PILOT_FINISHED_WITH_FAILURES`. Every other failure still stops the pilot.
  Full check passed (1,054 lib tests). Code review: round 1 one P2 (record
  publication failure treated as a timeout), fixed with a regression test;
  round 2 approved.
- Rerun prepared: standalone build `native-uneven-grid-pilot-r2-2-build` at
  `ab905b307`, executable `a376148b`; review record `809ec67f`; upstream issue
  unchanged (16:48 UTC). Checkpoint round 1 approved conditional on storage;
  storage: removed rebuildable build caches and the superseded October 7
  long-preparation diagnostic's 180 raw traces (manifest `e0dece80`); user
  lowered the launch floor to 80 GiB (64 GiB cap + 16 GiB reserve,
  `user-storage-decision.json`); checkpoint round 2 approved. Preflight passed
  with 98.3 GB free. Records: `target/uneven-grid-pilot-preparation-20261023-r2`.
- User approved the exact run; fresh preflight passed (91.5 GiB free).
  `uneven-grid-pilot-20261023-r2-2` ran 18:07:51-about 18:13 UTC and stopped
  PILOT_BLOCKED: 30 launched, 29 returned, 1 condition validated. First
  failure: the same point as r2-1 (event 1 switching, 56.6 ps / 0.5 fF,
  level 0): ngspice exited 1 after 143 s with "Timestep too small" at
  18.95 ns (node v_in_a#branch); levels 1 and 2 returned. A simulator
  non-convergence exit is neither a timeout nor a numerical trace failure, so
  it was fatal by design. Reporting defect: the printed failure detail names a
  cancelled duplicate ("not dispatched"), not the real cause. Label consumed;
  no retry. Record: `terminal-observation.json` in the r2 preparation.
- User chose a further rerun that also records solver aborts. Implemented in
  `dcd802d0f` and `728173d28`: label `uneven-grid-pilot-20261023-r2-3`,
  contract `bc2c8111`; an ngspice exit is recorded as `solver_aborted` only
  when its whole stderr is the exact transient "Timestep too small" abort
  transcript (other lines, such as file or resource errors, stay fatal); the
  failure detail names the stopping error. Full check passed (1,057 lib
  tests). Code review: round 1 one P2 (convergence text could mask a raw-file
  I/O error), fixed; round 2 approved.
- Prepared: build `native-uneven-grid-pilot-r2-3-build`, executable
  `d1f5bc09`; upstream issue unchanged (19:11 UTC); checkpoint round 1
  approved conditional on storage. About 19 GiB of free space disappeared
  outside the project between 18:07 and 19:11 UTC (cause not found; no large
  new files, snapshots or swap growth). Build caches removed again; the user
  lowered the floor to 70 GiB (64 GiB cap + 6 GiB reserve); checkpoint round
  2 approved, noting the thin margin and completion risk, which the user
  accepted in the exact-run approval. Launched 01:29:32 UTC October 24 after
  a fresh preflight (76.3 GB free). Records:
  `target/uneven-grid-pilot-preparation-20261023-r3`.
- r2-3 finished 07:21 UTC October 24: PILOT_FINISHED_WITH_FAILURES, 142 of
  145 conditions validated; 795 launches, 1,304 returned, 510 reused, one
  `solver_aborted` (the known event 1, 56.6 ps / 0.5 fF level-0 point);
  event 3 at 10 ps with load indices 1 and 2 failed refinement (smooth
  current difference over budget between levels). No retry; deadline and
  code identity held. Record: `terminal-observation.json` in the r3
  preparation; attempt in `native-uneven-grid-pilot-r2-3-build/scratch`.
- Pilot analysis done (read-only, commits `97ddd7150`-`cf50498df`; results
  `docs/development/uneven-grid-pilot-results.md`; outputs
  `target/uneven-grid-pilot-analysis-20261024-cf50498d`): anchors 2x apart
  pass all 90 graded comparisons (4 inverter blend errors, 6 skipped); 4x
  apart fails at NAND2 fast slews and flip-flop 8-16 fF. The inverter
  production phase blend errors on 8 of 10 close fast-slew pairs (the plain
  quantile blend passes them, as a diagnostic). Inverter and NAND2 settle by
  +12 ns; MUX2 and flip-flop stay 0.40 and 0.91-0.93 nA above their matched
  controls at +16 ns (window not established). Evidence review round 1
  required changes (settling baseline hid decay; withdrawn decay and window
  claims); round 2 approved.
- User chose: fix the inverter blend and size the full run (no runs).
  Fixed in `8bb0e61d1`: a knot whose normalized time rounds onto a phase end
  now ends that phase (root cause: input-corner jumps a few zeptoseconds
  before -half on the long first phase). All 336 saved outer-twelfths
  predictions regenerate byte-identically; the pilot's inverter checks now
  grade with the production blend (6 of 6 at 2x, 3 of 4 at 4x; 96 of 96
  graded factor-2 checks overall). Full check passed (1,060 lib tests);
  independent review approved.
- Sizing: `docs/development/full-calibration-sizing.md`. A factor-2 grid is
  about 11 x 11 per event: about 10,200 conditions, 32,000 simulations,
  410-450 GiB of raw traces and 2-10 days on 4 workers; about 55 GiB free.
- User decisions (October 24): delete each condition's raw traces after it
  validates (retention amendment added to AGENTS.md; also to be integrated
  into `main`); failed points are recorded and later rerun with safer settings
  under review; measure MUX2 and flip-flop settling first with a long-window,
  calibration-only probe on those two cells.
- Settling probe implemented (uncommitted at this note):
  `docs/development/settling-probe.md`; route `probe-settling`, label
  `settling-probe-20261024-r2-1`, contract `826326b9`, matrix `64bf4ce2`;
  72 MUX2 and flip-flop events at the grid corner, +48 ns window, 648
  requests and 288 distinct decks. The pilot case kinds now serve two pinned
  designs; the canonical pilot-kind list is their union, and the pilot route
  and analysis use the pilot's own list.
- Probe code review: round 1 two P2 (the probe profile accepted pilot ladder
  points of shared events 12/42; terminals recorded 1,000,000 samples),
  fixed in `2e8ba8688` (designs bind exact conditions; real sample limit);
  round 2 approved. Full check passed (1,065 lib tests).
- Storage (October 24): free space fell to 11 GiB because `load_inputs`
  leaves an input snapshot per call (about 1,000 per full check, 15 MB
  each). The reviewed two-phase cleanup helper, unchanged, removed 12,640
  stale exact snapshots (181.7 GiB) after an independent configuration
  review; 101 evidence-pinned snapshots kept. Records:
  `target/project-space-cleanup-20261024-input-snapshots`. Follow-up: stop
  tests leaving snapshots.
- Probe prepared: standalone build `native-settling-probe-build` at
  `2e8ba8688`, executable `6e81f78f`; review record; upstream issue unchanged
  (18:11 UTC); preflight passed (192 GiB free, 64 GiB floor). Records:
  `target/settling-probe-preparation-20261024-r1`.
- Probe run: checkpoint approved, user approved the exact run, launched
  18:48 UTC October 24; `PROBE_COMPLETE` 03:51 UTC October 25. 72 of 72
  conditions validated, 648 requests returned, 288 launched once, 360 reused,
  no failure or retry; longest simulation about 18 minutes.
- Probe analysis (read-only, `04424e7e5`, `eabbc694e`; note
  `docs/development/settling-probe-results.md` at `772281656`; outputs
  `target/settling-probe-analysis-20261025-eabbc694`): within 0.1 nA of the
  matched control by +48 ns, MUX2 19 of 24 and flip-flop 31 of 48; largest
  residual at +48 ns 0.21 and 0.44 nA; six unresolved events sit below their
  control. No window up to +48 ns settles every event. The same decks took
  about 2.5-3 times as long at +48 ns as at +16 ns. Evidence review: round 1
  found two wording errors in the note (run and analysis clean), round 2
  approved. Full check at `eabbc694e` passed (1,395 Rust tests, 64 Python
  tests, formatting, whitespace).
- User decision (October 25): keep the +16 ns window for every cell; MUX2 and
  flip-flop final currents are documented as not fully settled
  (`full-calibration-sizing.md`).
- Snapshot leak fixed for tests: in test builds a snapshot that `load_inputs`
  created is removed when its last manifest copy is dropped; other builds
  are unchanged. A full check left the candidate's snapshot count unchanged
  (683 before and after; 1,397 Rust tests, 64 Python tests). Stale snapshots
  from earlier checks remain until a reviewed cleanup.
- Run speed: 177 pilot decks identical to calibration 54 decks (apart from
  stop time) ran a median 11.2 times slower. Calibration 54 ran as an
  `Interactive` launchd job; every job since October 19 ran as `Background`
  (kept on the two efficiency cores). The full calibration's job should be
  `Interactive`; about two days is then expected (`full-calibration-sizing.md`).
- The October 24 retention amendment is now in `main` (`83a240931`).
- User decision (October 25): the full-calibration grid is 11 slews and
  per-cell loads 2x apart up to 32 fF, then uniform sixths, plus 64 and 128 fF
  for the clock buffer: 11,418 conditions (`full-calibration-sizing.md`).
- Grid type, profile and model format done (plan
  `docs/development/uneven-grid-calibration-plan.md`, steps 1-3; commits
  `c6f2f2c33`, `d94bdd29d`): `CalibrationGrid::UnevenFactorTwo` from manifest
  `df2189c7` (provisional limits), policy profile in `uneven_grid` (+16 ns,
  candidate54 recipes without the 7 x 7 event-34 overrides), model format 5
  with non-square tables (fixed a square-only row index). Every existing
  admission refuses the new profile. Full check passed (1,403 Rust tests, 64
  Python tests); the ignored full-size model test passed (about 4 GB, 19 s).
  Independent review: round 1 two findings (admission leak, square-only
  diagnostic), fixed; round 2 approved. Reviews:
  `target/uneven-grid-implementation-review-20261025`.
- Step 4 done (commits `66b2a4b30`, `ee99680ce`, `ac16ed77c`; plan
  Progress): route `calibrate-uneven-grid` with its own admission; failures
  recorded as in the pilot; each validated condition's row saved and read
  back, then its three switching raws (never shared: 34,254 switching and
  1,194 control decks from rendering all 102,762) retired through a
  descriptor anchor: removal record first, exclusive move aside, recheck,
  removal; control raws stay; `raw-removal-manifest.json` prepaid, synced
  and read back. Manifest `4ab6dd85`: 600 s per call, 10 days, 48 MiB raw,
  256 KiB streams and records, 512 GiB reservations (215.6 GiB with no
  failures; the run stops after about 2,100 invalid conditions). Full check
  passed (1,418 Rust tests). Review: round 1 five findings (model chunk cap,
  path re-resolution, row read-back, manifest durability, tolerance), round
  2 two (sync-failed removal listing, macOS-only tests), all fixed; round 3
  approved. Two unrelated timing tests failed once each under load and passed
  in isolation and on rerun.
- Full run prepared (records: `target/uneven-calibration-preparation-20261025-r1`):
  standalone build `native-uneven-calibration-build` at `ac16ed77c`,
  executable `776e2b08`; review record, upstream issue unchanged (16:42 UTC),
  contract `02f0abb0`, `Interactive` launch job, preflight (120 GiB floor).
  Independent run checkpoint approved, no findings. User approved the exact
  run ("Yes, launch it"); launched 16:56:43 UTC October 25 as
  `uneven-calibration-20261025-r2-1` after a passing preflight (163 GiB free).
- The Mac ran on battery and slept 18:14-18:33 UTC; caffeinate -s holds sleep
  off only on AC power. Four NAND2 calls (event 3, 1.5 ns, loads 8-11, level
  2) were frozen during sleep and recorded as timeouts (963 s, the clock
  counts sleep). The user, on battery, asked to stop; SIGTERM at 18:59:26 UTC
  gave a clean stop, `UNEVEN_CALIBRATION_BLOCKED` ("cancelled before
  dispatch"): 6,735 requests returned, 8 recorded numerical failures, 25
  cancelled, 95,994 not run; 735 rows saved; 2,205 switching raws removed and
  all listed in the manifest. Job unloaded. The label is consumed and cannot
  be resumed.
- Relaunched fresh as `uneven-calibration-20261025-r2-2` (records:
  `target/uneven-calibration-preparation-20261025-r2`) at 01:54:05 UTC October
  26 on AC with the lid open. Same build, inputs, limits and job settings;
  contract `f3af7b54` changes only the label, issue status (upstream rechecked
  01:45 UTC, unchanged) and duration text. Change checkpoint approved, no
  findings; user said "start the fresh test"; preflight passed (160 GiB free).
  The stopped r2-1 attempt and its raws stay as evidence.
- r2-2 finished 02:36 UTC October 28 (about 48.7 h, no sleep):
  `UNEVEN_CALIBRATION_FINISHED_WITH_FAILURES`, exit 0, summary `a4ca9acf`.
  All 102,762 requests answered (102,752 returned, 10 numerical failures);
  35,448 decks launched (exactly the distinct-deck count), 67,314 reused.
  11,390 conditions validated, 28 invalid: 10 solver aborts (events 1, 2 x3,
  34 x5, 35; the four at events 1-2 repeat r2-1 exactly) and 18 that failed
  the condition checks (events 3, 7 x6, 21, 23, 33, 35, 44, 48, 58 x2, 64,
  70 x2). 34,170 switching raws removed, all in the manifest (`a418291c`).
  No model (by design). Run used about 20 GB; 136 GiB free. Job unloaded.
  The stderr line reads "calibrate blocked:" for any outcome with a failure
  detail; wording only, to fix with step 5.
- Step 5 done (commits `66621b01f`, `aeee3285a`;
  `docs/development/uneven-grid-failed-point-rerun.md`): route
  `rerun-uneven-grid`, policy `e9d2a80f` listing exactly the 28 conditions,
  three ordered stricter switching recipes (a: TRTOL x 0.5; b: same with KLU
  and SPARSE swapped; c: TRTOL x 0.25 and VNTOL x 0.5); each later rung runs
  only what earlier rungs left invalid. Source summary and every case record
  checked before any label. Full check passed (1,427 Rust tests, 64 Python).
  Review round 1: one finding (a stopped rung dropped unrun points), fixed;
  round 2 approved. Stderr wording fixed.
- Rerun launched 15:00:45 UTC October 28 as `uneven-rerun-20261028-r2-1`
  (rungs `-a`, `-b`, `-c`; records:
  `target/uneven-rerun-preparation-20261028-r1`): build
  `native-uneven-rerun-build` at `aeee3285a`, executable `e336b277`, contract
  `5651075c` (80 GiB floor), upstream issue unchanged (14:52 UTC). Run
  checkpoint approved, no findings; user said "continue till the test with the
  failed conditions is running"; preflight passed (145 GB free, AC, lid open).
- Rerun finished 15:37 UTC (37 min), exit 0,
  `UNEVEN_RERUN_FINISHED_WITH_FAILURES`; each rung finished with failures and
  chains to the previous summary. Rung a validated 18 of 28, b 2 of 10
  ((1,4,10), (34,7,9)), c 2 of 8 ((7,1,3), (48,5,7)). 22 fixed, so 11,412 of
  11,418 conditions are now validated. Still invalid (event, slew, load):
  NAND2 (7,0,5), (7,1,4), (7,2,2) fail refinement at levels 1/2 in all rungs;
  MUX2 (23,2,4) and clock buffer (34,5,9), (34,6,14) abort "Timestep too small"
  at an input source in all rungs. 66 switching raws removed, all in the
  manifests. About 3.8 GB used; 130 GiB free. Job unloaded.
- User chose to diagnose the 6 first. Replay of retained outputs (ignored
  test `replay_uneven_grid_conditions`; no simulator run; details in
  `docs/development/uneven-grid-failed-point-rerun.md`): all 6 fail at an
  input ramp's start corner. NAND2 event 7 x3: levels 1/2 classify the corner
  current step differently (jump vs fast excursion), 4.9-21.2 µA, identical
  in all four runs, so a comparison problem, not accuracy. Clock buffer
  event 34 x2: ngspice stops at that corner; the failing level moves between
  runs. MUX2 (23,2,4): missed by under 1% in r2-2; every rung stopped ngspice
  at an earlier input corner.
- User chose (October 28, "ok proceed"): fix the corner comparison for the
  three NAND2 points and fill the three crash points from neighbours in the
  model. Commit `99da351d8`: comparison revision 15 (`corner_steps`; for a
  jump at an input corner resolved at one level only, the step's end is a
  paired landmark) selected only by a second fixed rerun policy (`3d732a30`,
  rung `d`, calibration recipe unchanged) for (7,0,5), (7,1,4), (7,2,2).
  Full check passed (1,433 Rust tests, 64 Python); review approved, no
  findings; run checkpoint approved.
- Ran `uneven-corner-rerun-20261028-r2-1` 17:51 UTC (build
  `native-uneven-corner-rerun-build`, executable `a1a78663`; records
  `target/uneven-corner-rerun-preparation-20261028-r1`): complete in under a
  minute, all three validated, decks and parsed raw data identical to r2-2's.
  11,415 of 11,418 conditions validated. Job unloaded.
- Step 6 model assembled (commit `0fea8ff7f`,
  `docs/development/uneven-grid-model-assembly.md`): route
  `assemble-uneven-model`, policy `f1c7c6b1` naming the five source summaries;
  each condition takes the first source that validated it; (23,2,4),
  (34,5,9), (34,6,14) are filled with the model's own blend of their two
  measured axis neighbours, stored as grid-cell averages. Fill method chosen on
  calibration rows by leave-one-out (model blend 3-13% of peak for the clock
  buffer against 6-35% pointwise; mixed for the MUX2). Full check passed
  (1,436 Rust tests; one unrelated git-adapter timing test failed once under
  load, passed alone and on rerun); review approved, no findings.
- Assembled `uneven-model-20261028-r2-1` (build
  `native-uneven-model-assembly-build`, executable `4e375ac0`; records
  `target/uneven-model-assembly-preparation-20261028-r1`): model `3cc94429`,
  947.5 MB in 904 chunks, sources 11,390 / 18 / 2 / 2 / 3 plus 3 fills,
  summary `3c726c32`. Same hash as the dry run and the reviewer's
  reproduction. No simulator ran; no accuracy claim.
- Held-out design (user decisions October 28,
  `docs/development/uneven-grid-held-out-design.md`): 336 points, two slews
  by two loads per event at cell centres (60 and 879.17 ps; 6 fF and 7/12 of
  each load range); fill-adjacent points reported separately (one: event 23
  at 60 ps, 6 fF); calibration-point pre-check first.
- Pre-check (commit `e694654f8`, review approved; run
  `uneven-precision-check-20261028-r2-1`, 31 min): 84 calibration nodes
  re-simulated with raws kept; all 84 pass the October 21 precision rule,
  largest share of any ceiling 0.91%, raw timing 0.13% of 2 ps. Rule frozen.
- Held-out set and predictions (commit `bd6419340`, review approved):
  `HeldOutSet::UnevenCellCentres`, coordinate hash `7ae8e6a8`; 336
  predictions saved from a clean checkout before any reference,
  `target/uneven-held-out-predictions-20261028`, index `ddcde948`, reproduced
  byte for byte by a source-only rebuild and by the reviewer.
- Native held-out route (commits `41a12aff8`, `40f149067`; design in the
  held-out note; user chose October 28 to record and retry failed
  references): new contract kind, reference policy `fe0fc2ba` from the
  uneven calibration profile, that calibration's per-call limits, recorded
  timeouts and solver aborts with retries by rungs a-c (at most 16
  conditions), fill-adjacent case 92 outside the main result, compact
  summary rows, `prepare-acceptance-uneven`. Tests found a reservation
  overflow (fixed: 168 GiB ceiling). Code review round 1 failed (unchecked
  failed-call files, summary overflow, unbounded retry memory); all three
  fixed; round 2 passed (`d4edc1fc`; one stale comment at the top of
  `coordinator.rs`, left until after the run). Full check passed (1,460
  Rust tests, 64 Python).
- Prepared (October 28): clean build `native-uneven-acceptance-build-r2`,
  executable `393f0da2`, build inputs `dd2e870e`; records
  `target/uneven-acceptance-preparation-20261028-r2`. Contract
  `98614d645e5a5f945d3dc453d6b0583a1688a467b3d3ef3708d99350cb579500`,
  label `acceptance-20261028-r2-uneven-1`. Read-only preparation reproduced
  all 336 predictions; plan check and supervisor check passed (150.8 GB
  free, floor 116.0 GB). Space (user-approved): removed the dev debug cache,
  the reviewer's scratch clone (probe patches and logs kept in the r1
  preparation) and the old dry-run copy. Do not rebuild the dev debug cache
  until the run ends.
- Contract checkpoint (GPT-6.1-Sol): pass, `fd5fae12`; two low notes (the
  same stale comment; one read-only check run from the build tree, no
  writes). User approved the exact run ("yes", position 5121, 02:12 UTC
  October 29). Grant `ea6e1ce0` (10 new records; 49 existing unchanged).
  Launched via launchd at 02:14 UTC October 29 (153.5 GB free, AC power);
  contract `.started` and the uneven cell-centre catalogue marker written.
- Result (08:20 UTC October 29, about 6 h): **INVALID**, runner exit 2. All
  3,024 simulations returned, none failed or retried, every call on
  `40f149067`, longest 38 s. 295 of 335 main conditions graded and all
  passed (closest 84% of an allowance); fill-adjacent case 92 passed. 40
  had no valid reference: all four points of flip-flop events 37, 41, 45,
  49, 57, 65, 73, 75, 81, 83; 40 exceed the 16-retry cap, so no retry ran.
  Job booted out. Label and set consumed; nothing promoted.
- Cause (offline replay, commits `1ba4b5916`, `d1a0dc4a7`; reproduces all
  336 outcomes): first failing check is the static-control quiescence
  prerequisite. The held-out charge floor 2e-17 C (copied from the 7 x 7
  policies; calibration uses 1e-12 C) is exceeded at every point by two held
  states, CLK=1 DE=0 Q=1 with D=0 (1.08-1.09 x) or D=1 (1.01-1.02 x); all
  other states at most 0.88 x. The calibration-node pre-check shows the same
  values; it graded only the precision rule. Later reference checks never
  ran on the 40; their model errors were not computed. Note:
  `docs/development/uneven-grid-held-out-results.md`; records
  `terminal-observation.json` plus addendum in the r2 preparation; analysis
  `target/uneven-acceptance-analysis-20261029`. Evidence review
  (GPT-6.1-Sol): round 1 changes required (wording, exact-call replay),
  fixed; round 2 pass. Coordinator header comment fixed.
- User decision (October 30): fresh held-out set at new coordinates. Design:
  `docs/development/uneven-grid-lower-cells-design.md`. Commits `eee520495`
  to `4d58878f5` on `cell-current-fast-calibration`; `tools/check full` passed
  at `076da2a1d`, focused route and supervisor tests at `4d58878f5`.
  - Rule: static controls keep the same mean current as the 7 x 7 policies,
    1.25 nA, which is 3e-17 C over this 24 ns window. The event floor and
    every other limit are unchanged. All 68,508 calibration control rows
    pass at no more than 0.73 x the limit.
  - Set `HeldOutSet::UnevenLowerCellCentres`: one cell lower on each axis
    (30 and 630.83 ps; 3 fF and 5/12 of each load range), 336 conditions, no
    fill-adjacent condition, coordinate hash `e06f6ae5`.
  - Pre-check, every required reference check on calibration nodes: the 84
    saved October 28 nodes and 84 new ones
    (`uneven-lower-precheck-20261030-r2-1`, 30 min) all pass; largest gated
    share 0.82-0.91%. Fifteen reported, non-gated control magnitude checks
    exceed their ceilings on each set, as approved October 21.
  - Predictions saved before any reference, index `72fa4a02`, reproduced byte
    for byte; deck index `5b95ff0a`. Reviews: code rounds 1 (changes
    required, wording) and 2 approved, final code and security pass.
  - Prepared: contract `d7885566`, label
    `acceptance-20261030-r2-uneven-lower-1`, build of `4d58878f5`, records in
    `target/uneven-acceptance-preparation-20261030-r1`. Plan and supervisor
    checks pass.
- User decision (October 30): the October 28 run's 3,024 raw outputs were
  removed for disk space, with `raw-removal-manifest.json` in its native
  prefix. Decks, summaries, case reports and reviews stay. Re-scoring that run
  would need about 6 hours of re-simulation first. 125 GiB is free; the run
  needs 108 GiB at launch.
- Mistake, October 30: `cargo clean` in this checkout, run without looking or
  asking, deleted private files from its `target` folder, with no backup.
  Lost: the October 21 scaled-precision diagnostics (regenerable with
  `POWERSCOPE_REPLAY_SCALED_PRECISION=1`), `full51-mechanism-diagnosis-20261014`
  (older private scripts name its `analyze.py`), `recovery-verification-20261021-r3`,
  side records beside the October 21 predictions, and development logs. The
  October 21 predictions, all run evidence and `docs/benchmarks/results` are
  intact. Record: `target/uneven-rule-analysis-20261030/dev-target-loss-20261030.md`.
- Result, October 31: `acceptance-20261030-r2-uneven-lower-1` ended **INVALID**
  (user's yes at app position 5817, directly after the request; summary
  `32e4f4f6`, about 6 h 9 min, all calls returned, no promotion). 335 of 336
  conditions graded: 332 passed, 3 failed, 1 had no valid reference. The label
  and set are consumed. Note: `docs/development/uneven-grid-lower-cells-results.md`;
  records in the preparation folder; analysis in
  `target/uneven-result-analysis-20261031`. Evidence review (GPT-6.1-Sol):
  round 1 changes required (diagnosis wording, no change to the outcome), fixed;
  round 2 pass.
  - Failures: MUX2 cases 68, 69 (t90, 1.18 and 1.15 x allowance) and 110 (t10,
    1.01 x). Each mark sits on a plateau where the current crosses its baseline,
    so a shift of under 1.1 points of activity moves the time past the allowance.
    The cause of the prediction's error is not established. The failures stand.
  - Invalid: NAND2 (7,0,0), a corner step comparison problem, not simulator
    accuracy. Revision 15 validates the main traces and rung `c` in diagnosis but
    not rungs `a`, `b`, and the held-out policy does not include it. Its model
    error was not computed. The new cell's corners included three of calibration's
    28 failed conditions; the design did not check that list.
  - The amended control rule worked: all 40 flip-flop conditions blocked on
    October 28 were graded and passed.
  - This run's 44.3 GiB of raw outputs stay until the next decision. 78.6 GiB is
    free; another run needs 108 GiB.
- Calibration timing study, November 1 (user chose it, `keep working`): no
  simulator, hide-one on the model's own rows, plan and criteria committed first.
  Note: `docs/development/uneven-grid-timing-study.md`; outputs in
  `target/uneven-timing-study-20261101*`. 26,714 graded checks. No model change
  follows. Close checks had too few timing failures (15, rule 20) to decide; wide
  ones point against plateaus (8.4% exposed) and against transport (14.4%). A
  test-only sign-separated blend failed its criteria (close timing 15 to 37). The
  cause of t90 misses stays unknown, and a plateau exemption has no calibration
  support. Corner steps: use revision 15 from the main pass in any future set; all
  six event 7 points and all 336 fresh-set references validate under it. It does
  not cover a main pass that keeps every level raw. Calibration rows cannot measure
  factor-2 fast-slew cells.
- User chose new calibration points inside fast-slew cells (November 1). Plan:
  `docs/development/uneven-grid-interior-probe.md`, fixed before any point runs.
  2,070 off-grid points at model cell centres, about 12 events per position, 7,308
  simulations, about 8.2 h, about 17 GiB. Route `rerun-uneven-grid`, rung `q`, policy
  `258309a5`; pilot kinds keep the points apart from nodes, and rows never enter a
  model. Full check passed at `450acdb8b` (commits `f34fe9627` to `450acdb8b`). Code
  review: round 1 and 2 changes required (grading rules; the row tag gap was found
  by tests first), round 3 pass. Grader agrees with `Model::predict` on activity and
  marks at 336 real-model points; the timing study reproduces byte for byte.
- Run finished November 2 with user approval: build
  `native-uneven-interior-probe-build`, executable `9da26ef7`, label
  `uneven-interior-probe-20261101-r2-1`, 8 h 21 min, 2,058 validated, 12 invalid (same
  kinds as the full calibration). Records:
  `target/uneven-interior-probe-preparation-20261101-r1` and
  `target/uneven-interior-probe-analysis-20261102-r1`. Run checkpoint round 1 found
  one issue (storage worst case overstated); fixed by rewording and a disk guard job,
  tested on fake processes, not re-reviewed. The guard never acted.
- Result (`docs/development/uneven-grid-interior-probe-results.md`): rule 3, settled.
  `r` 3.54% (3.43% to 3.71%), 66 failed: 51 averaged current, mostly just over the
  allowance, and 14 timing marks. They sit in 28 of 420 event and slew-cell pairs,
  many of them near-repeats across load, and the 80-160 ps cell stands out for MUX2 and
  the flip-flop. Evidence review round 1 reproduced the decision; its record and
  wording corrections are made, not re-reviewed. No model or limit changed.
- Diagnosis (`docs/development/uneven-grid-interior-diagnosis.md`), no simulator: the
  averaged-current misses are edges 2 to 4 ps off on steep slopes, mostly at the input
  ramp's end. Comparators fixed at `2568ff5ff`: four-slew 66 to 127 failures, phase for
  all 66 to 175, so neither is proposed. Review reproduced both; its wording corrections
  are made, not re-reviewed. Whether closer nodes help is unmeasured. `tools/check
  focused` passed on the test-only switch (`9468fa5a9`); production regrades byte for
  byte. No model or limit changed.
- User chose the closer-slew pilot (November 2, "go with 1"). Plan:
  `docs/development/uneven-grid-closer-slew-pilot.md`, rules fixed before any point
  runs. 146 saved probe rows (66 failed, 30 near, 50 other) are graded again from
  anchors a quarter and three quarters of the way through each factor-2 slew cell,
  plus 10 node checks: 582 conditions, 2,613 simulations, about 2.9 h, about 13 GiB.
  Policy `d7ff2ec0`, route `rerun-uneven-grid`, rung `q`. Code review: rounds 1 and 2
  (GPT-6.1-Sol) changes required, round 3 (Claude Opus 5.5, user's choice after Codex
  hit its usage limit) approved `818ab896f`; its one test note is `cca6aee38`, not in
  the build. `tools/check full` passed at `818ab896f` (1,492 Rust / 53 ignored, 64
  Python). Run checkpoint (Opus 5.5): pass, four wording and record notes, handled in
  the approval record.
- Launched November 3, 04:20 UTC, with the user's advance approval: build
  `native-uneven-closer-slew-pilot-build`, executable `36b002d9`, contract `e72d3999`,
  label `uneven-closer-slew-pilot-20261102-r2-1`. 25 GiB floor (below the standard 32
  GiB) and launch only at 29 GiB or more; 31.3 GiB free; disk guard stops it at 8 GiB.
  Records: `target/uneven-closer-slew-pilot-preparation-20261102-r1`.
- Finished 07:17:50 UTC, 2 h 57 min: 579 validated, 3 invalid (refinement), 1,737
  switching raws removed (manifest `04a54f4b`), 12.29 GiB kept, guard never acted.
- Result (`docs/development/uneven-grid-closer-slew-pilot-results.md`): rule 2,
  settled. `r'` 0.349% (0.309% to 0.371%) against the probe's 3.54%; 55 of 66 failed
  points clear (all 24 flip-flop, 24 of 30 MUX2, 48 of 51 averaged current), no other
  point fails, all 10 node checks exact. MUX2 holds 0.239%. Four of the 10 still
  failing got slightly worse (inverter (0,3,3), MUX2 event 27), so their cause is not
  slew spacing. Evidence review (Opus 5.5) reproduced the decision and the grading byte
  for byte; its note corrections are made, not re-reviewed. Records:
  `target/uneven-closer-slew-pilot-analysis-20261103-r1`. No model or limit changed.
- User chose a closer look at the 10 still failing ("1", November 3). Note
  (`docs/development/uneven-grid-closer-slew-remaining-failures.md`), saved rows only,
  not reviewed: three event 27 points come from mixing two loads (the early burst does
  not change with load, but its share does), and closer slews do not touch them; four
  timing marks sit on flat stretches and improved; the inverter's t90 jumps between
  rows. Clearing event 27 alone would leave `r'` at 0.229%.
- User chose the closer-load pilot ("1", November 3). Plan
  `docs/development/uneven-grid-closer-load-pilot.md` (`c59787480`, review notes in
  `73cfe6011`): the same 146 targets and closer slews, with loads a quarter and three
  quarters across each load cell; rules compare with the closer-slew pilot under each
  reading. Code `ba440a4d6`: the grader takes its anchors' loads and regrades the
  closer-slew pilot byte for byte. `tools/check full` passed (1,498 Rust / 54 ignored,
  Python). Code review r1 and run checkpoint r1 (Claude Opus 5.5; Codex out of usage
  until November 4): approved and pass, minor notes handled.
- Prepared, not launched: build `native-uneven-closer-load-pilot-build`, executable
  `10a52ae5`, contract `92fd21f7`, label `uneven-closer-load-pilot-20261103-r2-1`; 594
  conditions, 2,958 simulations, about 3.35 h, 34 GiB floor. Records:
  `target/uneven-closer-load-pilot-preparation-20261103-r1`. Free space is about 16
  GiB, so it needs the probe's and closer-slew pilot's kept raws retired first (plan
  `3264c7fa`, 2,004 traces, 27.9 GiB, not applied), an exception for cited baselines.
- User approved both ("Yes to both (Recommended)", November 3). Raws retired first:
  2,004 traces, 27.9 GiB, manifests `104e6146` and `a0adc12c`, decks and rows kept.
  Launched 14:35:51 UTC, finished 17:54:52 UTC: 591 validated, 3 invalid (clock buffer:
  one refinement failure, two solver aborts), 1,773 switching raws removed (manifest
  `50c5158e`), 16.37 GiB kept, guard never acted. Summary `d6603d05`.
- Result (`docs/development/uneven-grid-closer-load-pilot-results.md`): rule 1,
  settled. `r''` 0.102% (0.102% to 0.142%) against the closer-slew pilot's 0.349%;
  63 of 66 failed points clear, none newly fails, all 10 node checks exact. Event 27's
  three pass, as predicted. Left: inverter (0,4,4) t90 1.03, MUX2 (24,3,5) t90 1.68,
  MUX2 (29,4,5) t50 1.02. Evidence review (Opus 5.5) accepted, reproduced the decision
  and grading byte for byte; its minor notes are made, not re-reviewed. Records:
  `target/uneven-closer-load-pilot-analysis-20261103-r1`. No model or limit changed.
- Sized (user: "ok proceed"; `docs/development/uneven-grid-refined-sizing.md`, no
  simulator): A, closer slews and loads everywhere, 31,872 conditions (20,454 new),
  about 62,500 simulations, 3 to 3.6 days, about 21 GiB; B, closer loads only for
  inverter, NAND2 and MUX2, 11,558 new, about 2 days; C, slews only, not enough.
  About 26 GiB free; A needs about 37 to 43 GiB at launch.
- User chose A ("ok go wth option A", November 3). Plan
  `docs/development/uneven-grid-refined-plan.md`, fixed before any simulation. Code:
  `CalibrationGrid::UnevenRefined` from manifest `8182cf60` (16 slews; 23/25/29 loads;
  31,872 conditions), its profile, route `calibrate-refined-grid` with policy rung `n`
  (the 20,454 new nodes, calibration recipe, revision 15). Tests: every uneven node
  renders byte-identical decks on both grids; no new node is a consumed held-out point;
  new nodes at the probe's points render the probe's decks. Exact size: 63,654
  simulations (2,292 controls), 3.0 to 3.7 days, about 36.5 to 42 GiB kept, 66 GiB launch
  floor; the budget stops the run after about 750 invalid conditions. `tools/check full`
  passed at `84b5f2089` (1,507 Rust / 55 ignored, Python). Code review r1 (Claude Opus 5.5,
  Codex out of usage): approved, no P1/P2; its P3 notes are made after the reviewed commit
  (plan wording, reservation test, full deck-identity test, a comment).
- Prepared from `84b5f2089`: build `native-uneven-refined-run-build`, executable
  `93266402`, contract `e2ea1a07`, label `uneven-refined-calibration-20261103-r2-1`
  (attempt `-n`). Run checkpoint r1 (Opus 5.5): pass; its notes handled (preflight hash
  check in launch.py; exception wording). Records:
  `target/uneven-refined-run-preparation-20261103-r1`.
- User approved both ("Yes to both (Recommended)", November 3). Raws retired first as
  approved (closer-load pilot as an exception for a cited baseline; October 30 held-out
  run, consumed): 4,216 traces, 60.56 GiB, manifests `e916376b` and `fe0ca449`, record
  `target/project-space-cleanup-20261103-refined-run`. Re-checking the October 30 run
  now needs about 6 h of re-simulation and its own decision.
- Launched 00:03:06 UTC November 4 with 82.8 GiB free (floor 66); guard running.
  Expected end November 7, about 00:00 to 16:00 UTC. Keep AC power, lid open, no
  restarts or large builds; do not touch the build checkout.
- November 5, mid-run: free space fell to 32 GiB (flip-flop events slower, about 20 s
  per call; other use on the disk about 16 GiB). Removed this checkout's debug compile
  cache (20 GiB). User then asked to free calibration 54's raw space ("free this space
  up"): its 13,020 raw traces removed from all three copies (39,060 files) after each
  matched the archive seal `5f9b21d8`; manifest `90269c37` in the r2-54 archive, record
  `target/project-space-cleanup-20261105-full54-raw`; freed 148.8 GiB, about 198 GiB
  free. No non-raw file was removed.
- Finished about 12:00 UTC November 7 (3.5 days), `UNEVEN_RERUN_FINISHED_WITH_FAILURES`:
  20,404 of 20,454 new nodes validated, 50 invalid (13 solver aborts, 37 refinement).
  Summary `2bcf8bd4`; all 654,342 recorded hashes match; 61,212 switching raws removed
  (manifest `1348d2c8`). Result: `docs/development/uneven-grid-refined-run-results.md`.
- Evidence review r1 (Opus 5.5): accepted; its note fixes are in the result note. The
  October 24 amendment does not name this run; its deletions rest on the user's November 3
  approval of contract `e2ea1a07`.
- Failed-point rerun: policy `uneven-refined-rerun-policy.json` (`6c534fb6`, the 50 with
  rungs a, b, c and revision 15) in `d5e54658d`, route `rerun-uneven-grid` on the refined
  inputs; tests in `b6d1e77ab`. `tools/check full` passed (1,514 Rust tests, 64 Python).
  Code review r1 approved; run checkpoint r1 passed. Prepared: build
  `native-uneven-refined-rerun-build`, executable `ae53f871`, contract `e37ac47a`, label
  `uneven-refined-rerun-20261107-r2-1`, about 1 to 3 h, 40 GiB floor. Records:
  `target/uneven-refined-rerun-preparation-20261107-r1`.
- User approved the exact rerun, including its raw deletion ("Yes, start it
  (Recommended)", November 7). It ran 18:38 to 19:28 UTC, `UNEVEN_RERUN_FINISHED_WITH_FAILURES`:
  rung a validated 38 of 50, b 4 of 12, c 0 of 8. Eight remain invalid (four refinement
  in every rung, three solver aborts at input ramps, one abort-then-refinement). 20,446 of
  20,454 new nodes have rows. Deletions rest on the user's approval of contract `e37ac47a`.
  Summaries `b28a1688`, `0800b53e`, `141dee9a`; all recorded hashes match. Result in
  `docs/development/uneven-grid-refined-run-results.md`.
- Rerun evidence review r1 (Opus 5.5): accepted; note fixes applied.
- Refined model assembled: `uneven-refined-model-20261107-r2-1`, model `4ed25c8d` (format 6,
  2.64 GB), summary `4a4cc647`; 31,872 rows (11,415 carried, 20,446 new, 11 fills). Code
  `57a7b2231`, `466696686`, `38bb0bb7e`; review r1 two findings fixed, r2 approved; the dry
  run found and fixed two gaps (axis lengths, a fill record's rounding). `tools/check full`
  passed at `466696686` (1,519 Rust tests). Optional review notes left: build the summary's
  source list before reserving the label; a default test of the revisions.
- Model check (calibration rows only): node check exact (2,058 of 2,058 probe rows stored
  unchanged); off-node 20 of 1,150 closer-pilot anchors fail (1.74%, all t90; flip-flop
  event 58 at the limit, MUX2 event 24, inverter event 0). The plan's rule is met: next is
  the slow-slew probe, then a new held-out design. Grader `4f2c0b157` with the count fix
  `2456d0dca`; output `target/uneven-refined-model-check-20261107-r1/graded-r2`.
- Model check review r1 (Opus 5.5): accepted, reproduced three ways; minor notes applied.
- Refined model probe: the user chose option 2 (slow and fast cells) on November 8. Plan
  `docs/development/uneven-grid-refined-probe.md`: 1,680 cell-centre points (ten per event
  in each slew region) and 10 node checks, 7,245 simulations, about 8.2 to 10 h, about
  31 GiB kept. Rule: weighted failure rate at most 0.2% leads to a new held-out design.
  Code: policy fixture, case list, route, grader test `refined_probe_grade`; analysis
  script in `target/uneven-refined-probe-preparation-20261108-r1`. `tools/check full`
  passed.
- Code review r1 approved `918f817da`; run checkpoint r1 passed (contract `ef8dc1d1`,
  executable `c2b465c8`). The user approved the exact run, including removal of each
  validated point's switching raws (no written rule covers this run; the manifest's rule
  text cites October 24). Launched 02:41 UTC November 9 as
  `uneven-refined-probe-20261108-r2-1` (attempt `-q`); records in
  `target/uneven-refined-probe-preparation-20261108-r1`.
- Result (`docs/development/uneven-grid-refined-probe-results.md`): finished 12:02 UTC,
  9 h 21 min; 1,689 of 1,690 validated, no call failed; all ten node checks exact. 3 of
  1,675 graded points fail (all flip-flop timing: event 40 t10 in the slowest slew cell at
  two loads, event 58 t90 at its limit), r = 0.179%: rule 1, settled, but right at the
  line (one more failure would be rule 2). Evidence review r1 (Opus 5.5) accepted,
  reproduced independently; corrections applied. 5,067 switching raws removed under the
  user's approval (manifest `223a877f`); 31.1 GiB kept.
- Held-out design (user: "yes", November 9): `docs/development/uneven-grid-refined-held-out-design.md`.
  336 points, two slews by two loads per event in cells of its own, drawn by a fixed hash from
  cells clean of the probe, the closer pilots, the consumed sets and hard nodes.
- Known misses: the user chose a fix with Claude Fable 5.1, kept only if confident. Rules fixed
  first (`docs/development/uneven-grid-refined-miss-fix.md`); three candidates graded; Fable's
  run-consistent lobe-aligned blend (A4) qualified: probe failures 3 to 0, model check 20 to 3
  (inverter event 0, unchanged), hide-one 1,736 to 1,504, nothing newly failing at probe or
  model-check points. Adopted as model format 7 (`94c7fa86d`, review r1 fixes `ce97d618d`, r2
  wording `ecb3cb66d`; `tools/check full` passed). Model `34d48aab`
  (`uneven-refined-aligned-model-20261109-r2-1`, summary `932c26dd`), same measured rows,
  regraded through its own prediction path with the same results. Nothing is left out.
- Draw computed after its rule was committed: `draw.json` `afe6deb1`
  (`target/uneven-refined-held-out-design-20261109-r1`).
- Held-out route for format 7 (`b392ff453` to `07a9642ea`): set `RefinedDrawn`, reference
  policy `69f8d166` with revision 15, pre-check policy, contract kind, preparation
  `prepare-acceptance-refined`. Code review r1 (Opus 5.5): approved, P3 fixes in `be6373886`.
  Dev predictions index `1c9de33e`; launch floor 117.0 GB.
- Pre-check (user: "Yes, start it"): `uneven-refined-precheck-20261109-r2-1-p`, 84 of 84
  validated and passing every held-out reference check, so the policy is frozen unchanged.
  Evidence review r1 accepted. 9.03 GiB of raws kept. Details in the design note.
- Held-out run prepared (records `target/uneven-refined-acceptance-preparation-20261109-r1`):
  clean build `native-refined-acceptance-build` at `8b669f4d4`, executable `fbce6bf1`, build
  inputs `2d41103a`. Official predictions from a second clean copy reproduce `1c9de33e`
  (`target/uneven-refined-held-out-predictions-20261109`). Contract
  `cc5d6dea0c830b1886bbbfc4d1a425fd685213e6e2b3fc77abfdfbf275b900b1`, label
  `acceptance-20261109-r2-refined-drawn-1`. Plan check and supervisor check passed (141.8 GB
  free). Code/security review `f26a1454` and contract review `425debd5` (Opus 5.5): pass, P3
  wording only (same-event static controls at 122 event-and-load pairs were simulated earlier by
  the closer-load pilot and refined probe; no switching reference existed). Job written, not
  loaded; grant.py written, not run.
- Space (user: "Remove both", November 9): the refined probe's 2,178 kept raws removed (33.0 GB,
  manifest `58f16b81`, records `target/project-space-cleanup-20261109-refined-probe-raws`) and
  the fast-calibration debug cache cleared. Do not rebuild it during the run.
- User approved the exact run ("yes", app position 10663, 23:15 UTC November 9). Grant
  `81786bb3` published (10 new records; 73 existing unchanged). Job loaded 23:16:06 UTC;
  supervisor and runner started, simulations running. Do not touch
  `native-refined-acceptance-build`, the preparation folder or the predictions while it runs;
  avoid large disk use.
- Result: PASS. Finished 05:26 UTC November 10 (6 h 10 min): 336 of 336 pass, 0 fail, 0 invalid,
  no retries, 3,024 calls returned, all 9,774 bound files and per-call code records verified.
  Largest model share 0.78 (NAND2 event 7); 332 points below 0.45. Note:
  `docs/development/uneven-grid-refined-held-out-results.md`. Evidence review (Opus 5.5) r1
  `60dca5e6` changes required (static-control wording: 1,992 of 2,016 control calls repeat earlier
  pilot and probe decks; no switching reference existed), fixed in `d25cc6987`; r2 `0e51375f`
  accepted. Job booted out. 44.2 GiB of raws kept.
- User decision November 10 ("proceed with both"). Portable evidence filed:
  `docs/benchmarks/results/2026-11-10-cell-current-refined-held-out-acceptance` (12,821 files,
  181 MB, `sha256.json`, `not-copied.json`; script and output in
  `target/refined-held-out-portable-archive-20261110`). All 9,774 summary-bound files and 3,024
  decks check. Private records, the model library and raws stay local.
- **Model `34d48aab` is the accepted five-cell model** (first promotion). Library (2.5 GB,
  2,518 chunks, re-hashed at sealing) stays at
  `target/uneven-refined-acceptance-preparation-20261109-r1/candidate/library/`. Protected as
  its live baseline: that folder, the predictions, this run's 44.2 GiB of raws in
  `native-refined-acceptance-build`, and the nine calibration sources' evidence and raws
  (`native-uneven-calibration-build`, `-rerun-build`, `-corner-rerun-build`, `-refined-run-build`,
  `-refined-rerun-build`). The pass supports only these 336 points under these policies.
- GitHub (user request, November 10): branch `cell-current-fast-calibration` pushed without raw
  traces (`*.raw`, `*.raw.gz`; full history is 13.6 GB, over GitHub's 2 GB push limit). It was
  rewritten with `git filter-repo` in a throwaway clone, so GitHub commit IDs differ from local
  ones; map in `target/github-push-20261110/commit-map.txt`. The local branch is unchanged and
  has no upstream; never push it directly. GitHub reports the repository moved to
  `bhrugu-setlur/droop` (the old URL redirects).
- Space (user: "Oct 7 run + all replaced runs", November 10): removed 48,364 raws of superseded
  runs from 149 locations (424.3 GiB listed, 154.2 GiB on disk; many are APFS-compressed), each
  location's manifest `raw-removal-manifest-superseded-raws-20261110.json` written first. This
  includes the October 7 run (accepted48), superseded by the promotion. Kept: the accepted
  model's runs above and git-tracked archives. Records:
  `target/project-space-cleanup-20261110-superseded-raws`; survey
  `target/project-space-survey-20261110`. Free space now about 212.6 GiB.
- Next (user decision): the five-cell milestone now has an accepted model; choose the next step
  (for example, bringing this branch's work into `main`). The fast-calibration debug cache can
  be rebuilt now.
- This set's one recovery is used and comparison results now exist; it must
  not be rerun without a new explicit decision. Next (user decision):
  independent review of the 33 completed conditions; then model work for the
  outer grid cells and, separately, a fix for the macOS process-group
  signal failure before any future native run.

## Fresh held-out preparation and precision rule: October 21, 2026

- Runner fix committed and reviewed on `cell-current-fast-calibration`
  (`59ff02e1a`, `4c14401c1`): the first stopping error and every later one
  are kept in order.
- Correction to earlier notes: adjacent ngspice levels agree within 1.01 aC in
  all 8,232 calibration pairs. Precision failures came from the gap between
  the raw curve and its reconstructed/resampled copy, plus static-control
  background. Predictions are graded against the raw curve.
- User decisions (October 21): scaled ceilings with raw level differences
  only; event 57 static-control activity reported but not gated (settling,
  quiescence and control convergence still apply); fresh held-out coordinates
  at 1/12 and 11/12 (amendment `6c3e4eeb5`).
- Implemented: outer-twelfths set (`c3c17ab1a`, `eaa7190b3`), the new
  reference policy and rule (`3b954a1c3`), coordinate binding of every
  simulator run (`36b9143c8`). Replay of the exact approved route on all
  4,116 calibration54 references: 4,116 pass (fixed rule: 152).
- 336 outer-twelfths predictions saved from clean commit `eaa7190b3` before
  any reference, index `0e511e5e`, reproduced byte for byte by a source-only
  rebuild: `target/outer-twelfths-predictions-20261021`.
- Checks: `tools/check full` passed at `17454b3ad` (1,362 Rust tests / 33
  ignored, 63 Python tests, formatting, whitespace). Two unrelated timing
  tests (`process.rs` escaped writer, R3 git adapter) each failed once under
  load earlier and pass alone. Reviews (GPT-6.1-Sol, extra-high):
  all commits through `17454b3ad` reviewed with no open code issue; each
  finding was fixed.
- Disk: about 88 GB free on the evening of October 21; the run floor is
  134.8 GB. A full checkout of this
  repository is about 64 GB, so clean builds use source-only exports.
- Next: native route and contract for the outer-twelfths policy (contract,
  preparation, authorization, launch checks, deck index, supervisor), storage
  reclaim, contract checkpoint, then exact-run approval. Plan:
  `docs/development/acceptance-scaled-precision-plan.md`. No native run,
  held-out reference or promotion occurred.

## Candidate54 recovery test stopped invalid: October 21, 2026

- `acceptance-20261021-r2-full54-recovery-1` stopped at 02:23:26 EDT
  (06:23:26 UTC), after 1 hour 48 minutes 4 seconds. Runner exit 2 and the
  automatic scientific summary report `invalid`. The supervisor completed
  normally (launchd exit 0), reaped the runner and verified stream closure;
  that supervisor exit does not establish a passing scientific result.
- Status verified at 10:17 UTC: service not running, one launch only, no native
  process remains. There are 424 returned requests out of 3,024 (14.02%) and
  426 native call folders. Forty-seven conditions have all nine proofs, with
  one additional returned proof. Two interrupted-process records say not started.
- Existing automatic case records report eight passing conditions, 39 invalid
  because `reference_precision_failed`, and 289 `not_run`. These are unreviewed
  automatic results. No final held-out acceptance verdict is established.
  `accepted_library_updated` remains false.
- Read-only diagnosis found a reporting defect: worker errors are discarded,
  failure sets cancellation, and the final guard rejects that cancellation and
  overwrites the original failure with `terminal_deadline_or_identity_changed`.
  That label does not prove an expired deadline or changed source. The original
  stopping error is absent from the saved report. No supervisor sleep-query
  failure was recorded. All 294 compile-input byte hashes, governing bytes and
  retained executable still match; current exact Git status is clean. Historical
  in-memory metadata signatures were not saved, so metadata drift is unproven.
- Of 47 complete conditions, 39 failed reference precision. Stored flags show
  waveform-shape/energy failures in 33, static-control activity failures in 23,
  averaged-current failures in seven and timing failures in five (overlapping).
  Reference invalidity alone prevents valid acceptance even without the early
  stop. These counts read existing results; no metrics or references were rerun.
  Diagnosis: `readonly-failure-diagnosis-20261021.json` in the private preparation.
- Original and recovery evidence, all consumption markers and both producers
  remain protected. No retry, resume, cleanup, tests, new native calls, independent
  audit, archive or promotion occurred in this status check. Private records:
  `target/native-acceptance54-recovery-preparation-20261021-r1`, especially
  `runner-completion.json`, `launchd-execution-complete.json` and
  `terminal-status-observation-20261021.json`, in the `cell-current-inputs` checkout.
- Active development remains `cell-current-fast-calibration`, checked commit
  `b49c9b666ed8fccacf6a318a4ca784e9cda11b48`. Keep the unarchived measured build
  `native-full54-acceptance-recovery-build` / executable `a4fcfbce` untouched.
  All 56 worktree purposes remain current; the recovery producer now retains this
  stopped, unarchived attempt. The original 55 purposes remain below.
- Launch used contract `f547a8133edcf7de77ff543771e31a6618b01dff4f1778fb3dc905b23297ab17`,
  actual full user approval, code/security review `a2e7e3be`, independent exact
  recovery-contract/evidence checkpoint `80606dfb` and grant `795ec152`.
  Clean release, exact setup and software checks passed before launch: 1,351 Rust
  tests / 33 ignored, 63 Python tests run / three skipped, formatting and whitespace.
  No model, saved prediction, deck or numerical limit was changed for recovery.
- Next: preserve the first request error and cancellation cause in the runner's
  diagnostics, then review why the fixed reference error bounds are exceeded.
  Preserve the consumed single-use recovery boundary and frozen numerical limits.
  No code change, new run, recurring task, held-out tuning or promotion occurred.

## Candidate54 held-out test stopped: October 20, 2026

- `acceptance-20261020-r2-full54-1` stopped at 22:51:55 EDT October 20
  (02:51:55 UTC October 21), after 49 minutes 15.6 seconds. The supervisor
  recorded a two-second timeout of `/usr/bin/pmset -g assertions`, stopped
  the runner (exit -9), verified descendant closure and preserved the streams.
  This establishes a monitoring failure, not that the Mac actually slept.
- Bounded read-only status check at 03:36 UTC: service is not running, with one
  launch only; no runner or owned ngspice process remains. There are 212 returned
  native invocation proofs out of 3,024 (7.01%), two interrupted process-failure
  records and 216 native call folders. Twenty-three conditions have all nine
  proofs and one is partial; these counts are not scientific PASS results.
  No terminal scientific summary exists. The final test is incomplete.
- Original approval, authority, raw output, proofs and supervisor records remain
  retained. Contract and held-out catalogue consumption markers remain set.
  No retry, resume, deletion, evidence rewrite, model change or promotion occurred.
  Private records: `target/native-acceptance54-launch-preparation-20261020-r6`
  in the `cell-current-inputs` checkout; see `runner-completion.json` and
  `launchd-execution-error.json`. No recurring task or alert was created.
- Frozen contract `bb3b15888c5ad406d46b461c8e16a01a13cf0626271d0d841d2f53df7e69c48d`.
  Active development remains `cell-current-fast-calibration`, checked commit
  `3a37c27f5046034f4e9f45dea7295ba431c50b6b`. Retain the unarchived producer
  `native-full54-acceptance-build-r4`, executable `dbbfbc1e`, input index `6a306afe`.
  Independent code/security review `6b62f825`, exact-contract review `c47d948b`
  and the read-only setup check passed before the approved launch. Software
  checks passed: 1,345 Rust tests / 33 ignored, 35 Python tests run / three
  skipped, formatting and whitespace. No tests or code changes in this status check.
- Calibration54 remains a reviewed candidate with 17 nearby diagnostic misses.
  This interrupted test supplies no final accuracy or acceptance verdict.
  Candidate54, accepted48, both calibration build trees and original evidence
  remain protected. Free space was 166,725,361,664 bytes at 03:35 UTC.
- All 55 worktree purposes remain current: the original acceptance build and r2
  retain prior preparation producers, r4 retains this unarchived stopped run,
  and the other 52 purposes remain below. No cleanup was performed.
- Next: review the monitoring failure and preserve/review the incomplete actual
  evidence. The consumed held-out suite must not be restarted or resumed under
  the existing contract; any recovery proposal must respect that boundary.

## Project storage recovered: October 20, 2026

- Available disk space increased by 62,945,644,544 bytes during cleanup, from
  116,729,348,096 to 179,674,992,640 bytes (about 180 GB), observed at
  12:59:35 UTC. Other filesystem activity can affect the observed increase.
  This exceeds the unchanged proposed held-out floor of 134,832,527,971 bytes
  by 44,842,464,669 bytes. A future launch still needs its fresh storage check.
- Removed only 941 idle non-executable compiler files (2,580,467,372 logical
  bytes) and 3,913 unused exact input snapshots: 46,956 duplicate files /
  60,223,625,189 logical bytes. The same 12 canonical input files remain intact.
  The existing reviewed cleanup helper and its 22 passing synthetic tests were
  reused unchanged; no passing suite was rerun.
- Independent configuration review `61b0dab7`, complete hash/shape/owner/dependency
  preflight, separate actual-manifest admission and guarded apply all passed.
  Manifest `49fd98e3` was complete and fsynced before deletion. Final verification
  checked all 98 retained snapshots / 1,176 file hashes and signatures, retained
  directory signatures, the unchanged parent anchor, five protected archive and
  executable pins and all nine preparation source identities. Selected paths are
  absent. No raw trace, old archive, canonical source, executable, branch or
  worktree was removed or rewritten. Both measured build trees stay unchanged.
- Cleanup records in the `cell-current-inputs` checkout:
  `docs/benchmarks/results/2026-10-20-cell-current-project-space-cleanup`.
  Seal `93a7749be68d5b2e8136a345f1ea96b52238c5fed6fee083ca1fe101969cba9d`;
  24 indexed public files plus seal verified. Private original records remain in
  `target/project-space-cleanup-20261020`. All 52 worktree purposes remain current.
- Candidate54, its saved predictions and checked preparation code are unchanged.
  Next: complete the native contract and authenticated launch route, then the
  independent measurement checkpoint and exact-run user approval. Held-out
  references remain unopened. No run, promotion, recurring prompt or alert was
  started. Later builds/checks can recreate generated snapshots and compiler caches.

## Candidate54 preparation reviewed: October 20, 2026

- Full54 remains a reviewed, sealed calibration candidate (`38737f18`).
  The production interpolation diagnostics pass 403/420 nearby and 2,116/2,772
  wider checks, with zero invalid results. Seventeen nearby misses remain.
  Those wider anchor gaps establish neither held-out PASS nor FAIL. No passing
  overall condition was lost against53; no model or numerical limit changed.
- All 336 predictions are saved and verified before any held-out reference:
  129,348,409 bytes total, maximum 392,290 bytes; ordered index `5d1ae813`.
  All 328 non-inverter predictions match53 except their model identity.
- New read-only `prepare-acceptance54` passed. All 3,024 proposed deck entries
  retain the prior deck index `e85e5d5d`; the original full53 preflight report
  remains byte-identical. Native `accept` still refuses before input/dispatch.
- Full software checks passed: 1,328 Rust tests / 33 ignored, 35 Python tests
  run / three skipped, formatting and whitespace. Independent preparation/code
  review `12c640e0` passed with no material finding. Exact preflight executable
  `a394a016` is retained; this is development preparation, not native admission.
- Active branch remains `cell-current-fast-calibration`, parent `5060dae10`,
  with checked, uncommitted preparation changes. Measured builds stay unchanged.
  Separate preparation archive in the `cell-current-inputs` checkout:
  `docs/benchmarks/results/2026-10-20-cell-current-acceptance-preparation-r2-54`.
  Seal `3f4439e65f43ea717f2faa81da34b00a13f2e0abf09594dae0ede4096b4d7f8c`;
  all 373 indexed public files plus seal verified. Seven private originals,
  including machine records and the executable, remain retained and indexed.
  Preparation: `target/acceptance-preparation-20261020-full54`.
- Proposed resources remain 84,161,711,193 bytes with the unchanged free-space
  floor 134,832,527,971 bytes. Available space was 116,728,426,496 bytes at
  12:36:03 UTC October 20, below that floor; no launch-space admission passed.
- Next: complete candidate54's native contract and authenticated launch route,
  then its independent measurement checkpoint, fresh storage check and exact-run
  user approval. Held-out references remain unopened; acceptance and promotion
  have not started. Existing accepted48/full53/Q3/week-one/D37/full52 evidence,
  raw files, builds and executables remain protected. No cleanup, new worktree,
  native/replay run, recurring prompt or alert was started for this preparation.

## Full calibration 54 reviewed and sealed — October 20, 2026

- `calibration-20261018-r2-54` is a reviewed calibration candidate. All 4,116
  conditions passed strict saved replay and the independent evidence audit.
  Archive sealing and final read-only verification passed. Held-out acceptance
  has not started; accepted48 remains protected.
- All 37,044 requests returned: 13,020 fresh calls and 24,024 same-attempt aliases.
  Native execution took 13 hours 25 minutes; automatic capture/checks added
  3 hours 21 minutes, finishing October 19 at 05:05:05 New York / 09:05:05 UTC.
  Maximum native child: 62.937 seconds, below the frozen 120-second limit.
- Active branch `cell-current-fast-calibration`, checked commit
  `5060dae108aea0662bf1c6d81d00737b231fcd46`; approved inverter-only format4,
  1,024 fractions per phase for `f318ee26`/`e85edc86`. Other cells and numerical
  limits are unchanged. Protocol `e2bc6ae3`, admission `a2844781`, binding `5c86b6aa`.
  Candidate library: 277,069,787 bytes / 265 ordered chunks, SHA-256 `38737f18`.
- Independent audit `c3706c2d` and review `63b2599f` passed all 4,116 cases,
  13,020 raw structures, 37,044 component proofs, 74,088 endpoint comparisons
  and 24,696 adjacent pairs. Complete production smooth/one-sided algorithms
  were not independently rebuilt; those gates rely on original records and
  genuine strict replay `28cb5759`. No numerical limit was changed.
- Archive in the `cell-current-inputs` checkout:
  `docs/benchmarks/results/2026-10-19-cell-current-native-calibration-r2-54`.
  Seal `5f9b21d8739372f8bb941493d4b7bdb2016769c8db5b55ea895f140261ba0e2b`;
  final read-only receipt `6585cb5bc22f9d9cd686464de38018e5496fd762739a9488a06591b95a8d6b9f`.
  All 141,726 indexed hashes/sizes and exact file/directory coverage passed;
  141,727 total files include the seal. Verified 2026-10-20T05:02:03.282339+00:00.
- The single portable capture retains 257,256 declared sources: 141,715 public
  and 115,541 private, including all 13,020 raw traces. Original files, empty
  directories and signatures stayed unchanged. All 92 additional review/tool
  dependencies were checked before and after both finalization phases.
- Earlier refused capture-wrapper restart and startup-schema audit failure remain
  preserved with their BLOCKED reviews. Corrected offline checker `2d07ce70`
  passed 33 guards and an independently reviewed, separate full audit. Original
  measurement records, old failed outputs and old seals remain unchanged.
- Keep `native-inverter-phase-calibration-build` for full54's exact original/private
  evidence, inputs and executables, and `native-nand-baseline-calibration-build`
  for Q3/full53. Accepted48, full53 seal `8d867489`, Q3 seal `c532d2c3`, week-one,
  D37 and full52 remain protected. All 52 worktrees retain documented purposes;
  no evidence, cache, branch or worktree was removed at this handoff.
- Finalization ran once, exited 0, and its stopped one-shot service was removed.
  Both continuation and completion-alert tasks remain disabled. No native/replay
  rerun, held-out reference, acceptance or promotion occurred during finalization.
  Preparation: `target/inverter-phase-full-archive-preparation-20261019`;
  audit/review: `target/inverter-phase-full-evidence-preparation-20261019`.
- Candidate54 preparation and the remaining acceptance boundary are recorded
  above. This calibration archive and its final verification remain unchanged.

## Current state — October 17, 2026: full53 candidate reviewed and sealed

- **Full calibration `calibration-20261016-r2-53` completed; original-setting
  replay, independent evidence review, archive seal and final read-only
  verification all PASSED.** All4,116 conditions validate. Held-out acceptance
  has not started; the model remains a calibration candidate, with accepted48
  still protected.
- Candidate library:277,069,787 bytes/265 ordered chunks, identity
  `3d38f66cb783bf5ab9fc199c09d9fc7a407b8f071cd8a3f9a204ca64429f3912`.
  All37,044 requests returned:13,020 fresh calls/24,024 same-attempt aliases.
  Native execution took49,642.257840375 seconds; maximum child62.345909416
  seconds, below120. No retry/resume/subset/override/cross-attempt reuse.
- Independent audit `798079e6` passed4,116 cases,13,020 raw structures,
  37,044 component proofs,74,088 endpoint comparisons and24,696 adjacent pairs;
  genuine review `5ee81405` records the numerical reconstruction and host limits.
  Production smooth/one-sided gates remain checked through original records and
  genuine strict replay; their complete algorithm was not independently rebuilt.
- Archive in the `cell-current-inputs` checkout:
  `docs/benchmarks/results/2026-10-17-cell-current-native-calibration-r2-53`.
  Seal `8d867489adf2b194f309ad6f8f5f49efc397ed48a09320ae840aa130dcc27423`;
  final read-only receipt `cc1eadcb426ee295bf72c178e4aa700dfd7e37b4e0d8f48a012dc8a08c7d526b`.
  All141,691 indexed hashes/sizes and exact file/directory coverage passed;
  total141,692 regular files including the seal. Review/seal did not accept the
  model or authorize held-out references.
- All257,214 declared sources are covered:141,680 public/115,534 private.
  APFS clones retain exact portable bytes; original owned/native/private capture
  files, empty directories, raw, inputs and identified executables remain intact.
  Source signatures and private verification-record identities stayed unchanged.
  No old index/seal, protected raw or worktree was removed. Accepted48, currentQ3,
  week-one, D37 and full52 remain protected; historical D37 ctime disclosure
  `f5c2af9d` and full52 preservation seal `4bc95024` remain unchanged.
- Active branch `cell-current-fast-calibration`, checked commit `50c8e5902`;
  keep `native-nand-baseline-calibration-build` for the current candidate's exact
  original/private evidence and executables. Profile `e85edc86`, protocol
  `b1c3fc66`, actual native admission `dc584afe`, binding `6ef52d1a` unchanged.
  Archive helpers passed11 synthetic guards; auditor passed26. Existing production
  checks remain passed; no native or replay work was rerun for review/sealing.
- Final verification completed2026-10-17T19:12:54Z. Free disk145,282,146,304 bytes
  observed2026-10-17T19:13:33.288516+00:00; original launch storage estimate/floor and margins were preserved.
  Recurring continuation prompts remain **disabled**. No job remains running.
  Next: decide candidate promotion and freeze the separate held-out protocol;
  save predictions before any independently checked, explicitly approved held-out
  reference run. Never retry/resume this consumed calibration label.
  Preparation: `target/nand-baseline-full-evidence-preparation-20261017` and
  `target/nand-baseline-full-archive-preparation-20261017`.

## Previous result — October 16, 2026: full calibration 52 blocked

- **Full calibration `calibration-20261016-r2-52` is BLOCKED, not running.**
  Native execution ran 11:46:47–11:57:09 UTC / 07:46–07:57 New York October 16
  (621.704812 seconds). It validated 119/4,116 conditions; one is invalid and
  3,996 were not run. There were 1,079 returned requests, one failed and
  35,964 not run; 444 fresh native starts and 636 returned aliases.
- Failure: event 2, slew index 2, load index 4, level 0 (call 1044).
  ngspice exited 1 after 38.697627 seconds with `TRAN: Timestep too small`
  at 18.5778 ns, node `v_in_a#branch`. The saved diagnostic records no timeout,
  interruption, signal or stream-cleanup error; raw and diagnostic stream hashes
  match their record. The underlying numerical cause is not yet diagnosed.
- Both producers exited. Private closed capture and original-setting saved replay
  completed at 12:01:25 UTC. Replay has 119 validated/3,997 not replayed, matching
  the stopped result; no candidate library was generated. Independent evidence
  review and portable archive sealing remain pending. No retry has started.
- Active development branch `cell-current-fast-calibration`, checked commit
  `2aa764090ceebe4c6b4cb93cdae8887eb988a36c`. Clean measured build
  `native-clock-selective-midpoint-pipe-calibration-build` remains frozen.
  Runner `b78f4fab`, retained verifier `d732d8e6`, protocol `e2f8c0e0`, actual
  independent native-admission review `a55f2174`, root binding `dc1229d1`.
  Final executable preflight and fresh official issue/reply checks passed.
- Full scope: 4,116 conditions, 37,044 requests, 13,020 fresh simulator calls
  and 24,024 within-attempt aliases. Four workers, 120-second children,
  1,111,320-second outer limit and 768 GiB attempt cap. The outer limit is a
  maximum, not a runtime forecast. No retry, resume, subsets, overrides,
  cross-attempt reuse or held-out references are authorized.
- Prerequisite `clock-selective-midpoint-pipe-qualification-20261016-r2-1`
  passed all 690 conditions/6,210 requests: 2,592 fresh calls and 3,618 aliases,
  native wall time 12,515.106382 seconds. Saved strict replay, proof/stream/source
  and wall-time checks, independent raw audit and actual evidence review passed.
  Archive seal `065def18` and final read-only verification pass: 24,858 indexed
  files plus seal. This supports the frozen qualification only; no full result,
  held-out acceptance, general accuracy or signoff claim follows.
- The final paired storage estimate is **187,248,582,841 bytes**, with required
  free space **289,529,917,718 bytes**. All 6,210 paired requests reconcile;
  the planning factor increased to 1.5271274300745703, preserving every margin.
  Fresh native preflight observed 290,678,530,048 free bytes;
  startup observed 290,446,995,456. This is a planning
  estimate, not a guaranteed storage bound.
- Project cleanup removed 30,387 stale generated input copies, then 1,132 more,
  preserving canonical inputs, retained anchors and protected evidence. Results
  `86fef20b`/`c82bb26e` and root checks `720fc6d8`/`1614dfef` remain bound. A final
  idle development incremental-cache cleanup removed 3,954 cache files/41
  directories and retained its empty root (`1b62adea`). Observed free-space gains
  during these windows were 267.40 GB, 17.47 GB and 1.48 GB; gains are not
  exclusively attributed. These input/cache cleanups removed no simulator raw
  files and did not touch the measured build. Original SC1 and prior raw-retirement
  closure gates remain intact. No further cleanup is part of this run admission.
- Implementation checks remain passed: 1,282 Rust tests/33 ignored, 35 Python
  tests/zero skips, formatting/whitespace and independent implementation review
  `fc947eec`. Corrected closure helpers passed 46 synthetic tests; the full
  operator passed 43, with independent source and actual admission reviews.
  Prior blocked 656/690 qualification remains privately preserved (`80e0a54d`);
  original failures and evidence are unchanged. Passing D37 seal `f28af5bc` remains
  the promotion prerequisite. Required builds, executables and raw evidence stay.
- Next: independently review and preserve the stopped result, then diagnose this
  exact saved simulation before preparing any fresh attempt. This run label is
  consumed; do not retry or resume it. Existing evidence, raw files and executable
  remain retained. Held-out acceptance remains pending and separately approved.
  Preparation: `target/clock-selective-midpoint-pipe-full-calibration-preparation-20261016`.

## October 15, 2026: D33 launch (historical)

- **Full calibration has not started.** D33
  `full51-clock-split-no-bypass-grid-20261015-r2-1` started at 20:40:43 UTC
  (16:40 New York). Detached supervisor 62998 has parent 1; runner 63060.
  The 20:51:58 observation found four owned simulator processes, 129 raw
  outputs, AC power and an open lid. No process error was reported.
- Active development: `cell-current-fast-calibration`, commit
  `a5cfb29ede1416283b906d1a39dea6b00e3ed8de`. Clean measured build:
  `native-clock-split-no-bypass-grid-diagnostic-build`. Runner `468749d3`,
  retained verifier `b4d35cdc`, protocol `3ca814c8`, actual independent launch
  review `e578fcab`, root binding `3135f04f`.
- D33 uses the same 101 conditions and 909 fresh calls, with no aliases.
  Only switching 34/2/6 uses TRTOL 0.375; other clock calls retain 0.5.
  Three decks differ from D31 and 906 remain identical by coordinate.
  Physical inputs, timesteps, accuracy gates and resource limits are fixed:
  four workers, 120-second children, two hours total, 64 GiB reservation.
- Checks passed: 1,256 Rust tests/32 ignored, formatting/whitespace, Python
  35/three skips plus a separate NumPy-enabled 35/zero skips; 17 operator
  checks, all 909 compiled decks and seven release route refusals. The source
  checkpoint was recorded during the ordinary full check, honestly retained.
  The initial build storage refusal occurred before any worktree creation.
- Previous D32 is sealed `c53c545c`: five conditions validated, 96 incomplete;
  62 native starts/59 returns and a 120-second timeout at 34/1/1 level 0.
  Its original failures and one five-condition saved replay remain unchanged.
  D31's corrected archive remains sealed `b2123e1c`.
- Storage: HS11 removed 7,818 superseded Q3/interrupted-Oct10 raw copies after
  exact manifests; its current independent audit passed. The first audit's
  metadata-signature refusal remains, with unknown historical cause; matching
  bytes and a synthetic compressed-file probe do not erase that refusal.
  HS12 removed 4,458 abandoned Q10/Q13/Q16 raw copies after three manifests;
  its separate audit `e51f6652` passed, preserving all nonraw records and all
  ten other declared raw baseline dependencies. Both retirement tools closed 0.
- About 141 GB free satisfies the 121.33 GB qualification floor. The full-run
  floor remains at least 284.77 GB and is **not yet met**. Accepted48, live690,
  week-one, unarchived Q2 and active D33 evidence remain protected. Older
  32/37 protection has not been silently released. Further storage assessment
  is read-only; no unrelated user data or Docker files were removed.
- Next: supervise D33, retain and independently seal its actual outcome. Only
  a genuine 101-condition pass permits exact recipe promotion and the unchanged
  690-condition qualification. Then establish storage and actual full admission,
  start full calibration and verify native processes/outputs. No held-out work.
  D33 preparation: `target/clock-split-no-bypass-grid-diagnostic-preparation-20261015`.
  Complete-result closure helpers passed independent review and 46 synthetic
  checks; actual summary/archive/audit/seal remain unexecuted and gated.

## October 15, 2026, clock-recipe qualification startup (historical)

- User authorized continuing until full calibration starts. **Full calibration
  has not started.** Fresh `clock-truncation-qualification-20261015-r2-1`
  started at **04:18:15 UTC / 00:18 New York**. One-shot launchd supervisor
  PID 52960/parent 1; runner 52994. Actual native processes and raw outputs verified.
- Active development `cell-current-fast-calibration`, commit
  **e14586c9eb2dcefbedf24facb6985f0f11cd46c4**. Clean measured build
  `native-clock-truncation-calibration-build`, runner **5fcd8bb3**, retained
  verifier **5318cffa**. Profile **b6225d85**, inventory **ce147f68**;
  frozen protocol **6e77faa0**, actual independent launch review **b4b17bd8**.
- Same ordered **690 conditions/6,210 requests**, at most 2,592 fresh calls and
  3,618 same-attempt aliases; four workers, 120-second children, six hours total,
  256 GiB reservation, 121,332,826,112-byte free floor. AC/open lid checked;
  about 260.5 GB free before launch. No retry/resume/override/cross-attempt reuse,
  automatic full launch, model or held-out references in this attempt.
- All checks pass: 1,201 Rust/28 ignored, 35 Python/three skipped, formatting/whitespace;
  independent implementation/helpers **7e3e9f6d**, 44 combined helper tests and
  nine capture guards. Actual compiled exports 6,210 qualification/37,044 full (**506e690f** /
  **f3b3750e**) match all overlaps (nine current comparison/qualification, all 54/full).
  Seven actual release refusals and genuine closed six-pass evidence test pass.
- Prerequisite comparison passed all six conditions/54 fresh calls, 48 distinct
  decks: 273.652212292 s, max child 28.812284041 s, no aliases/timeouts. Strict replay
  and scientific review **3533e559** pass; archive
  `2026-10-15-cell-current-full51-clock-truncation-three-quarter-diagnostic`
  sealed **78c13b03**, final readonly 580 indexed+seal/415 directories/198 private PASS.
  Corrected recipe keeps CLK TRTOL 0.75 / EDF 0.5 / others 1 / RELTOL 7.5e-7 and
  every physical input and accuracy limit unchanged. This validates only six cases.
- Previous qualification remains blocked 188/690, sealed **3a3ae01c**, with
  genuine timeout and automatic capture failure preserved. New capture stores
  original nonportable provenance privately unchanged, with original/clone IDs.
  Old passing 690 raw, accepted 48, live baselines, predictions and week-one raw
  stay protected until their explicit supersession/retention conditions apply.
- Next: supervise qualification, strictly replay/capture, independently review
  and seal its actual result. Prepare conditional manifest-first retirement
  of superseded qualification raw, preserve storage margins and obtain actual
  full-run admission, then start full calibration. Held-out accuracy remains
  unvalidated. Preparation: `target/clock-truncation-qualification-preparation-20261015`.

## October 14, 2026, qualification startup (historical)

- User authorized continuing until a full calibration has started. Fresh
  `cell-truncation-qualification-20261014-r2-1` started at **02:17:52 UTC
  October 15 (22:17 New York October 14)**. Independent one-shot launchd
  supervisor PID 19327/parent 1; runner PID 19359. Native simulator outputs
  are being created. **Full calibration has not started.**
- Fixed scope: **690 conditions / 6,210 requests**, at most **2,592 fresh
  calls** and 3,618 same-attempt aliases; four workers, 120-second children,
  six hours, 256 GiB reservation. No retry, override or held-out work.
  The original qualification coordinates and every accuracy limit stay fixed.
- Active development is `cell-current-fast-calibration`, commit
  **584742c49850980bba87d987c6ec5cebf0ec9493**. Clean measured build:
  `native-cell-truncation-calibration-build`; runner **93e9ad57**. Exact profile
  **b2e00bc9**, inventory **bf94cdae**, frozen protocol **6cef682a**. Independent
  implementation review **e819f5a3** and actual launch admission **95a00e5a** pass.
  Checks: 1,196 Rust/26 ignored, Python35/three skipped, formatting/whitespace,
  actual 6,210/37,044 compiled exports, seven release refusals and 42 helper tests.
- The prerequisite five-case test passed **all 45 fresh calls and five of five
  conditions**, including exact strict replay and independent review. Archive
  `docs/benchmarks/results/2026-10-14-cell-current-full51-cell-truncation-half-diagnostic`
  on `cell-current-inputs`, seal **7b463864**; final integrity check passes.
  The promoted recipe preserves its decks: RELTOL 7.5e-7, TRTOL 0.5 only for
  clock buffer/flip-flop; other cells retain TRTOL 1. Physical inputs stay fixed.
- Storage preparation closed: **60,108** superseded raw copies removed after
  four exact manifests, result **cd79b523**. Independent audit **a3227e5c**
  verifies all removals and **618,759** retained files across nine roots;
  original seals unchanged. About **280.9 GB free** before launch, above the
  121.33 GB qualification floor. Accepted48, old passing690, original
  five-failure/three-pass/five-pass comparisons, predictions and week-one raw
  remain protected. No worktree or executable was removed.
- Next: supervise qualification, close/strictly replay/capture, independently
  review and seal its actual result. Then derive the full-run storage estimate
  with unchanged margins, finish any necessary storage preparation, obtain
  actual full admission and start the new full calibration. Held-out accuracy
  and a full-grid pass remain unvalidated. All 23 worktree purposes are kept.
  Current preparation: `target/cell-truncation-qualification-preparation-20261014`;
  full preparation: `target/cell-truncation-full-calibration-preparation-20261015`.

## Saved diagnosis and proposal (historical) — October 14, 2026, saved diagnosis complete; relative-precision proposal ready

- Latest simulator result remains the sealed r2-2 voltage comparison: both
  arms **BLOCKED**, zero of five conditions passed; all 45 corresponding
  sample bodies are identical. Baseline seal **79e5ee0b** remains unchanged.
- Checked 15 switching traces and the pinned ngspice47 error-control source.
  VNTOL is absent from the charge-based truncation formula. This supports a
  relative-precision test; active internal constraints and unique cause remain
  unproven. No checker defect or new accuracy claim is established.
- Prepared **45 fresh calls**, changing only **RELTOL 1e-6 → 5e-7**, compared
  with the retained, freshly reproduced baseline. Same physical inputs/gates,
  four workers, 120-second children, 30 minutes/4 GiB, 32 MiB raw cap and 40 GiB
  free floor. No retry, model, qualification, full-grid or held-out work.
  Half-step draft is not selected: a finest mux output would exceed the raw cap.
- Five helper tests and independent diagnosis/proposal review **3d403ef3** pass.
  No simulator ran, and source code, profiles, approval bytes, accepted
  calibration48, saved predictions and all original evidence remain unchanged.
- Proposal archive on `cell-current-inputs`:
  `docs/benchmarks/results/2026-10-14-cell-current-full51-relative-proposal`.
  Seal **b8011a75**; exact hashes/sizes/inventory/portability verify for 112
  indexed files plus seal, two private originals and four retained dependencies.
  Unselected draft decks are retained; no raw or worktree cleanup occurred.
- Active development remains `cell-current-fast-calibration` at **afa309b6756db5353ee29e5f3dd96667f93e6a0e**.
  All 18 worktree purposes remain; clean `native-full51-precision-replacement-build`
  keeps the current comparison baseline and private sealed dependencies.
- Next: obtain scope approval for the fixed 45-call proposal **f5632c63**;
  then implement/check its guarded route, canonical renders, clean build and
  actual independent admission before execution. Current proposal authorizes
  no launch. Preparation: `target/full51-post-voltage-diagnosis-20261014`.

## October 14, 2026, precision replacement reviewed and sealed (historical)

- Approved fresh `full51-precision-baseline-20261014-r2-2` and
  `full51-precision-voltage-half-20261014-r2-2` completed all **90 fresh calls**,
  with no aliases or retry. Baseline took **225.199 seconds**; tighter VNTOL
  took **226.765 seconds**. Both are **BLOCKED**, zero of five conditions passed.
- Baseline exactly reproduces the original five full51 failures. Halving VNTOL
  changed none of the five detailed comparison records or 45 corresponding
  binary waveform sample bodies. Both strict replays share **1348aede**.
  Accuracy rules and physical inputs remain unchanged; no library was produced.
- Independent scientific review **9c9b1340** and final archive audit **fcad795d**
  pass. Archive on the `cell-current-inputs` checkout:
  `docs/benchmarks/results/2026-10-14-cell-current-full51-precision-replacement`.
  Seal **79e5ee0b**; final read-only verification passes for 714 indexed files
  plus seal, 473 directories, 307 private dependencies and the pinned tool.
  All raw outputs/originals remain retained. Producers and supervisor are absent.
- Active development is `cell-current-fast-calibration` at **afa309b6756db5353ee29e5f3dd96667f93e6a0e**.
  The reviewed 36-call then 9-call correction kept both arms within the same
  4 GiB cap (1,759,510,784-byte reservation upper bound each). Core checks:
  **1,188 Rust passed** (23 ignored), Python35 (three skipped), formatting and
  whitespace. The subsequent configuration amendment passed focused8 (one
  ignored); 13 supervisor/capture and two archive helper tests passed.
- Keep clean `native-full51-precision-replacement-build` for this current
  failed precision comparison and sealed private build dependencies. All 18
  worktree purposes were reviewed; retained builds keep live baselines/private
  dependencies and the others keep active/unfinished work. No cleanup occurred.
- Original full51 seal **ef743c18**, stopped r2-1 **dbf64060**, proposal
  **3270e84d**, accepted calibration48 and saved predictions remain unchanged.
  This establishes only the five frozen conditions; the unique simulator cause,
  a full-grid pass and held-out accuracy remain unvalidated. No further native,
  model, qualification, full calibration or held-out work is authorized.
- Next: use saved evidence to choose the next focused diagnosis if requested.
  Preparation: `target/full51-precision-replacement-preparation-20261014`;
  final integrity: `target/full51-precision-replacement-archive-preparation-20261014`.

## October 14, 2026, precision proposal reviewed (historical)

- Latest native run remains `calibration-20261013-r2-51`: **BLOCKED**, 4,111
  of 4,116 conditions validated, no library. Original archive seal **ef743c18**
  remains unchanged; all previous evidence and accepted calibration48 remain.
- Independent diagnosis review checked all 15 failed-case switching traces and
  their measured input alignment. Wider/subthreshold native increments explain
  the recorded classification changes; short spikes also differ between levels.
  No arithmetic correction is supported by the examined rules/data. The unique
  ngspice cause and whether tighter precision resolves it remain unproven.
- Prepared and independently reviewed a fixed baseline versus **VNTOL ×0.5**
  proposal on **13/0/1, 34/1/3, 34/1/6, 47/6/4, 71/1/1**. All 45 baseline
  decks exactly match full51; only VNTOL changes in the 45 candidate decks.
  Four workers, 120 seconds per child, 30 minutes/4 GiB per arm, 40 GiB free
  before launch; 90 total fresh calls, at most one hour of native execution.
  Accuracy rules, physical inputs and other simulator settings stay fixed.
- Proposal contract **1262304d**, independent review **91842bed**, archive seal
  **3270e84d**. Exact hashes/inventory/private dependencies verify. Archive:
  `docs/benchmarks/results/2026-10-14-cell-current-full51-precision-proposal`.
  Full software checks pass: **1,181 Rust tests** (23 ignored), Python35 (three
  skipped), formatting and whitespace. Three analysis-helper checks also pass.
- Active branch remains `cell-current-fast-calibration`, parent `e4ec1ed4a`,
  with a checked, uncommitted test-only exporter. Existing native admission and
  measured clean builds are unchanged. Retained worktree purposes remain valid;
  exact proposal exporter is privately preserved. No cleanup or simulation ran.
- Next: obtain scope authorization for the reviewed 90-call proposal, implement
  and check its closed native scope, then perform actual independent admission
  and execute without repeated routine start-step permission. This proposal
  currently authorizes no native launch, broader qualification/full calibration,
  model or held-out work. Held-out accuracy remains unvalidated.

## October 14, 2026, full51 reviewed and sealed (historical)

- `calibration-20261013-r2-51` finished at **09:30:53 UTC (05:30 New York)**
  after **13 h 31 min 7 s**. All 37,044 requests returned: 13,020 native calls
  and 24,024 aliases. **4,111 / 4,116 conditions validated; five failed** the
  unchanged **1 µA** current refinement limit. Outcome **BLOCKED**, no library.
- Complete saved-data replay exactly reproduces every state, all validated
  convergence records and the five failure reasons. Five-case detailed replay
  shows changing jump classification in four cases; **47/6/4** fails with no
  classified jumps. The cause remains unproven. Other failures: **13/0/1**,
  **34/1/3**, **34/1/6**, **71/1/1**; none was in the passing 690-case subset.
- Independent evidence and final archive audits pass. Archive
  `docs/benchmarks/results/2026-10-14-cell-current-native-calibration-r2-51`
  is sealed at **ef743c18**; final read-only verification passes for all
  **178,467 indexed files** and the exact directory inventory. All original
  evidence, raw data and private dependencies remain retained; nothing removed.
- The original follow-through helper raised `KeyError('state')` after replay;
  its bytes, logs and actual error remain unchanged. A separately tested and
  reviewed reconciliation handles the nested case schema and passes. Five
  reconciliation tests and two portable-archive tests pass; no Rust changes.
- The brief user-reported lid closure is disclosed as a frozen host-condition
  deviation. Later docked-host observations do not prove continuous compliance
  or amend the protocol. All recorded child times remain below 120 seconds.
- Active development remains `cell-current-fast-calibration` at `e4ec1ed4a`.
  Retained worktrees were reviewed; clean `native-bounded-memory-qualification-build`
  keeps the exact executables and current five-failure baseline. No worktree,
  cache, raw cleanup, new simulation or held-out reference generation occurred.
- Next: focused saved-data diagnosis of sampling and jump classification before
  proposing a fix or another measurement. Accepted calibration48 and saved
  predictions remain preserved; held-out accuracy is unvalidated and its
  separate approval boundary remains unopened. Closed supervisor handoff:
  `target/source-point-quarter-full-calibration-preparation-20261013`.

## October 13, 2026, full51 launch (historical)

- `calibration-20261013-r2-51` started at **19:59:46 UTC (15:59 New York)**
  through the reviewed one-shot launchd supervisor. Supervisor PID90486 has
  parent1; runner PID90506 is active, native call directories/raw output confirm
  simulator work, and both owned sleep helpers are active. No completion or
  supervisor error is recorded at the launch observation.
- Fresh gates passed: AC/open lid, clean identified `e4ec1ed4a` build, exact
  executables/inputs/approvals, unchanged upstream issue/replies, unused outputs
  and **286,376,931,328 B free >284,766,399,125 B**. Protocol `b6090b2f`
  preserves all 4,116 conditions, 37,044 requests and numerical/resource limits.
  Active development remains `cell-current-fast-calibration`; measured build
  `native-bounded-memory-qualification-build` and retained worktrees stay intact.
- Expect 15–18 hours, followed by automatic saved-data checks/private capture.
  Next: inspect the actual terminal and follow-through, independently review
  the evidence, then archive/seal the outcome. Keep AC connected and lid open.
  Full-grid memory behavior and held-out accuracy remain unvalidated; no retry
  or held-out reference generation is authorized. Supervisor handoff:
  `target/source-point-quarter-full-calibration-preparation-20261013`.

- Read-only host check at **00:48 UTC October 14** confirms AC power, an
  online Dell P2422H display, external MX Keys/Logi M650 input, active owned
  sleep assertions and `AppleClamshellCausesSleep = No`. Apple defines this
  flag as no sleep on lid closure (external-display mode). This verifies the
  present configuration, not a deliberate closed-lid runtime trial. The frozen
  full51 protocol's AC/open-lid requirement remains unchanged; no global sleep
  setting, measured source or evidence was edited. Runner remains active.

## October 13, 2026, qualification sealed; full51 prepared (historical)

- Fresh `source-point-quarter-qualification-20261013-r2-1` passed all **690**
  conditions in **3 h 19 min 17 s**, with 6,210 returned requests, 2,592 fresh
  calls and 3,618 aliases. Strict production replay and independent evidence
  audit `349d7b27` pass. Seal `6cc3584a` indexes 43,938 files; final exact
  integrity verification passes. Current qualification raw remains retained.
- Interrupted full50 is independently closed and sealed at `10a3ae09`.
  Its exit was signal9 with no final numerical verdict or confirmed kill cause.
  Under the standing retention policy and reviewed exact manifests, **34,056**
  obsolete raw replicas from full50 and the superseded October12 qualification
  were removed. Every nonraw signature and both original seals are preserved;
  subsequent retained-file hash checks pass. Current calibration48, live
  baselines, week-one evidence, predictions and identified executables remain.
- Regenerable compiler incremental/object caches were cleared with executable
  identities checked. Closed storage verification observes **288.8 GB free**,
  above the unchanged **284,766,399,125 B** floor. Full estimate stays 184.1 GB.
  Recovery records: supervisor `target/calibration-memory-recovery-20261013`.
- Fresh full `calibration-20261013-r2-51` is prepared at checked/reviewed source
  `e4ec1ed4a`, clean build `native-bounded-memory-qualification-build`, runner
  `ff63aee3`, verifier `8d27e3e1`. All **37,044** exported decks match the prior
  full grid and all 6,210 qualification overlaps. Twenty-five fake helper tests,
  independent helper review `99fe6ce5` and final contract review `5f2af7bb` pass.
  Protocol `b6090b2f` retains every numerical/resource limit and all 4,116 cases.
- **Full51 has not started.** Actual final runtime preflight refuses the closed
  lid; AC power is present. No bootstrap or label consumption occurred. The
  reviewed launcher must freshly verify AC/open lid, storage, clean source,
  tools, inputs, upstream issue/replies and unused outputs before execution.
  Next: open the lid, keep AC connected, then run the already-reviewed
  `bootstrap_calibration.py` in supervisor
  `target/source-point-quarter-full-calibration-preparation-20261013`.
  Expect about 15–18 hours of calibration, followed by saved-data checks/capture.
- Full-grid memory behavior and held-out accuracy remain unvalidated. Held-out
  references/acceptance require their separate frozen boundary and approval.
  Active development branch `cell-current-fast-calibration`; sixteen worktrees
  retained for current work, exact executables or unique/private evidence.

## October 13, 2026, fresh qualification launch (historical)

- Fresh `source-point-quarter-qualification-20261013-r2-1` started at
  **12:58:56 UTC (08:58 New York)**. Actual runner and returned invocation
  proofs confirm progress; launchd owns supervisor PID76376 (parent1), outside
  the app process tree. Both native/supervisor sleep helpers are active.
  The frozen 690 conditions/6,210 requests, simulator settings, physical inputs,
  numerical gates and resource limits are unchanged. Expect 3–4 hours, followed
  immediately by strict saved-data checks and capture. Keep AC and the lid open.
- Active `cell-current-fast-calibration` is checked/reviewed at `e4ec1ed4a`.
  Completed full-calibration conditions now retain their checked model curves
  and portable proof details instead of dense finest traces. Model failures
  remain deferred to the original model stage. All original raw files remain.
  Five real saved native conditions reproduce exact rows and diagnostics:
  433,190–450,860 finest current points become 4,154–4,226 stored points.
  This verifies the conversion, not a completed full-run memory measurement.
- Full checks pass: 1,180 Rust tests (22 ignored), Python35 run (three skipped),
  formatting and whitespace. Actual independent source review `9fe644fd` has
  no findings. Separate normal/abnormal qualification helpers pass 35 fake checks
  and nine capture guards; seven compiled negative admissions consume no labels
  or native calls. Actual helper review `fdcc2441` and final admission `98f2c6ce`
  approve protocol `dc7c97bd`. New clean measured build
  `native-bounded-memory-qualification-build` is at the same e4 commit,
  runner `ff63aee3`, verifier `8d27e3e1`. All6,210 decks independently verify
  byte-identical to the prior qualification; all45 frozen probe overlaps match.
- Fresh launch rechecked the clean build, exact tools/inputs/legacy approvals,
  upstream decision-relevant issue/replies, unused outputs, actual AC/open lid
  and 167,596,679,168 B free >121,332,826,112 B. First live observation saves
  144 returned proofs; it is not a terminal or numerical verdict. Supervisor
  will capture closed partial evidence on abnormal native completion, including
  exits before output folders exist, without retrying or inventing a pass.
- Full calibration50 remains interrupted by signal9 without a scientific
  terminal; kill cause is unconfirmed. Original build `883637e15`, executables,
  partial files and frozen helpers remain untouched. Exclusive private capture
  runs separately in `target/calibration-memory-recovery-20261013/`; its first
  unsupported-system-Python job and records are retained, and the separate r2
  continuation uses Python3.14. Private capture and actual independent audit
  now pass: 180,428 indexed files, all9,624 raw/deck pairs, 26,856 returned proofs,
  17,232 aliases and all original bytes/empty directories verified. Audit `67b237d8`
  retains the interrupted/no-verdict classification. Supporting dependency
  supplementation and archive seal remain pending; no raw was removed/resealed.
- Next: interpret the actual fresh qualification terminal, finish strict checks
  and independent evidence review/seal, close the interrupted evidence, then
  establish full-calibration storage and a separately frozen admission. Full
  launch still needs >284,766,399,125 B; no full rerun or held-out work has begun.
  Candidate48, saved predictions, passing prior qualification seal `38a9a38c`
  and live baselines remain. Sixteen worktrees retain current work/evidence.
  Qualification handoff: `target/source-point-quarter-qualification-20261013-r2-1`;
  recovery: `target/calibration-memory-recovery-20261013` in the supervisor checkout.

## October 13, 2026, full calibration interruption (historical)

- `calibration-20261012-r2-50` stopped at **07:30:20 UTC (03:30 New York)**
  after **8 h 56 min 39 s**. Actual runner exit was **-9 (SIGKILL)**;
  no scientific terminal, model candidate or final pass/fail result exists.
  It saved **26,856/37,044 invocation proofs (72.5%)** and started 9,624
  native call directories. These counts describe retained work, not validated
  calibration conditions. No attempt was resumed or restarted.
- Kill cause is **unconfirmed**. Memory pressure is a strong suspect: the
  earlier live observation saw about 56 GB of swap on this 32 GB Mac, and
  full calibration retains dense finest traces across all conditions until
  model construction. Available macOS disk-write reports explicitly say
  action none; narrow unified-log checks did not identify the killer.
- Automatic follow-through also failed: it tried to read `summary.json` after
  the killed runner and raised FileNotFoundError. Original partial files,
  closed execution logs, identified executables and frozen helpers remain
  untouched; runner and evidence owners are absent. Private interruption
  observation and system diagnostics are retained in the supervisor handoff's
  `interruption-20261013/`. Complete partial capture, audit and seal remain
  pending. About **175 GB free** remains; a fresh full launch still requires
  more than 284,766,399,125 B under the unchanged admission contract.
- The passing 690-condition qualification remains independently sealed at
  `38a9a38c`. Active development is `cell-current-fast-calibration` at
  `883637e15`; measured `native-quarter-accounting-qualification-build` stays
  unchanged at that commit, runner `d619e6d2`. Candidate48, saved predictions,
  all prior evidence and the 211 GB storage cleanup remain preserved.
- Next: close and retain the interrupted evidence; bound full-calibration
  memory retention without changing calculations or limits, repair abnormal-exit
  capture, then test and independently review the changes. Establish sufficient
  storage and any required fresh qualification before a new identified full
  run. No native rerun or held-out work has started. Supervisor handoff:
  `target/source-point-quarter-full-calibration-preparation-20261012`.

## October 12, 2026, full calibration launch (historical)

- Fresh full `calibration-20261012-r2-50` started at **22:33:41 UTC
  (18:33 New York)** under the reviewed one-shot launchd supervisor, outside
  the app process tree. Actual runner and returned native proofs confirm work
  is progressing; both owned sleep helpers are active. Expect about 15–18 hours
  of simulation, followed by automatic private evidence capture and strict
  saved-data replay. Keep AC power and the lid open. No automatic retry or
  held-out run is authorized.
- Qualification `source-point-quarter-qualification-20261012-r2-1` completed
  all **690 conditions**, 6,210 returned requests, 2,592 fresh calls and 3,618
  within-attempt aliases, in **3 h 19 min 55 s**. Production replay, captured
  evidence audit and independent review passed. Archive index `38a9a38c`
  seals the result; separate final read-only verification passed all 43,940
  indexed files and exact coverage. This establishes the frozen qualification,
  not held-out accuracy.
- Active development remains `cell-current-fast-calibration` at `883637e15`.
  Clean `native-quarter-accounting-qualification-build` at the same commit is
  producing this full run, runner `d619e6d2`, verifier `dbc6e45a`. All 37,044
  full-grid decks independently verify: 4,116 conditions, 13,020 distinct calls,
  24,024 within-attempt aliases; every 6,210 qualification overlap is unchanged.
  Twenty helper check groups pass; existing full Rust/Python checks remain
  passing for this unchanged source. Actual independent admission `95de7a94`
  approves frozen protocol `d6658dcc`. Simulator settings, inputs, comparison
  rules and pass/fail limits are unchanged. Fresh launch rechecked source/tool,
  original approvals, upstream issue/replies, clean tree, unused outputs,
  AC/open lid and 311,970,054,144 B free >284,766,399,125 B.
- Local storage preparation recovered about **211 GB**: 10.4 GB of authorized
  Trainium artifacts/five unused Trainium worktrees, plus 201 GB through APFS
  sharing of identical closed input-library copies. All 13,232 snapshots,
  158,784 files, canonical inputs, paths, contents, permissions, modification
  times and directory identities remain verified intact; 39,696 large copies
  now share storage. The stopped first storage job and its records remain;
  the separately reviewed continuation verified the complete original inventory
  before and after sharing. No Droop raw evidence or worktree was removed.
  About 312 GB was free before this full run began.
- Next: interpret the actual full terminal and automatic capture/replay,
  independently review its evidence, then archive/seal the real outcome before
  promoting any candidate. Candidate48 and saved predictions remain intact;
  held-out acceptance retains its separate frozen contract and explicit approval.
  Fifteen Droop worktrees retain active/unfinished work or evidence pending
  retirement audit. Supervisor handoff:
  `target/source-point-quarter-full-calibration-preparation-20261012`;
  qualification: `target/source-point-quarter-qualification-20261012-r2-1`;
  storage: `target/input-snapshot-sharing-20261012-r2`.

## October 10, 2026, qualification archived; accounting fix checked

- Latest run `source-point-quarter-qualification-20261010-r2-2` finished at
  18:53:22 UTC (14:53 New York), after 3 h 21 min 37 s: **QUALIFICATION_BLOCKED**.
  All 672 completed conditions validated; 18 remain unfinished. It returned
  6,048/6,210 requests (2,538 fresh simulator calls, 3,510 aliases). There is
  no recorded accuracy failure among completed cases, deadline failure, or
  code-identity failure. Actual terminal hash `3218b487`.
- Cause independently confirmed: the fresh-call reservation incorrectly counted
  pending aliases against the 2,592 fresh-child limit. It refused the next
  72-request batch before dispatch, although that batch needed only 24 fresh
  children. The limit and simulator settings are unchanged.
- Fix committed on active development branch `cell-current-fast-calibration`
  at `883637e15`; pending native reservations now have their own count. Three
  focused tests pass, including two new regressions. Full checks pass: 1,177
  Rust tests, 22 ignored; Python 28 run/three skipped, formatting and whitespace.
  Independent code review found no actionable issue. The measured build stays
  at clean `929c1f3aa` with runner `c7d7719f`; it was never edited during evidence
  production. Review/check records are in the current supervisor handoff.
- Automatic strict saved-data replay passed the original states (672 validated,
  18 not replayed); exclusive archive capture and launchd follow-through finished
  at 19:40:29 UTC. Closed records have been supplemented. The independent
  captured-evidence audit and evidence review passed; archive
  `2026-10-10-cell-current-source-point-quarter-qualification-r2-2` is sealed
  at `7031b011` and remains BLOCKED. Final read-only verification passed all
  42,861 indexed identities and exact 42,862-file coverage. All original bytes
  and empty directories are retained. The separate auditor's endpoint-role
  mistake was fixed with synthetic regressions; measured bytes/limits unchanged.
  Interrupted r2-1 remains separately sealed at index `5538a361`, without a
  numerical verdict or known interruption cause.
- Next: prepare lossless storage compression for closed raw copies using the
  previously reviewed primitives, then a clean checked build and separately
  identified fresh 690-case qualification. Compression has not started; every
  readable raw byte/path and seal must remain. About 74.8 GB is free: roughly
  46.5 GB below qualification's unchanged 121,332,826,112 B launch minimum.
  Full calibration's 284,766,399,125 B minimum is about 209.9 GB short. No new native run, full calibration or held-out run has
  started. Candidate48, saved predictions, prior baselines and all user work
  remain intact. Fourteen worktrees retain their current purpose; none removed.
  Supervisor handoff: `target/source-point-quarter-qualification-20261010-r2-2`.

## Interrupted qualification — October 10, 2026 (historical)

- Qualification `source-point-quarter-qualification-20261010-r2-1` is interrupted
  without a scientific terminal. At 15:05 UTC the original wrapper, native runner
  and both owned sleep helpers were absent; tool session 50617 no longer exists.
  There is no completion record or error output. Cause and exit status are unknown.
- It saved 2,520/6,210 invocation records (about 41%). Last native file writes are
  14:28:12 UTC (10:28 New York); both sleep assertions report ClientDied at
  14:28:21 UTC, about 1 h 54 min after launch. This is neither a numerical pass
  nor an observed numerical failure. Partial original evidence remains untouched.
- The Mac is now plugged in with the lid open; normal sleep is restored.
  Interruption observations are in the supervisor handoff's
  `interruption-observation-20261010.json`; no attempt was resumed or relaunched.
- Next: establish why the supervised process tree ended, retain the incomplete
  attempt, and prepare an independently persistent launch before a fresh,
  separately identified qualification. Full calibration still requires a passing
  qualification, its own admission and sufficient disk space. No new calibration
  or held-out run has started. Existing passing five-case evidence remains valid.

## Qualification launch preparation — October 10, 2026 (historical)

- Fresh qualification `source-point-quarter-qualification-20261010-r2-1` is
  running from 12:33:54 UTC (08:33 New York), under active supervision. The
  latest user “ok go” authorizes this 690-condition run using the complete
  quarter-charge/125 fs setting that passed the sealed five-case probe.
  Accuracy limits and physical inputs stay fixed. Expect about 3–4 hours;
  the sleep-inclusive whole-runner limit remains six hours.
- Active development is `cell-current-fast-calibration` at `929c1f3aa`.
  The independent review found and fixed a failed-source retry across batches;
  the complete failed batch is retained before stopping. Final full checks pass:
  1,175 Rust, 22 ignored; Python 28 run, three skipped; formatting/whitespace.
  Both no-retry regressions, 10 operator checks, 10 follow-through checks,
  nine capture guards and seven compiled admission refusals pass.
- Clean build `native-source-point-quarter-qualification-build` is at the same
  commit, runner `c7d7719f`, verifier `9683dd27`. All 6,210 requests export
  correctly: 2,592 distinct decks, 3,618 same-attempt aliases; all 45 sealed
  passing probe overlaps are unchanged. Actual source review `70eb141d`, helper
  review `ccc13163` and final admission `c6f22eec` approve protocol `6f7d2beb`.
  Launch preflight verified all identities/provenance, fresh issue/replies,
  unused outputs, AC/open lid and 133,778,219,008 B free >121,332,826,112 B.
- The reviewed foreground wrapper keeps the Mac awake through native execution
  and immediately begins strict saved-data replay and exclusive capture at the
  official terminal. Exit zero is not a scientific pass. Closed execution logs
  must then be supplemented, independently audited and sealed. No model or
  held-out references are generated. Handoff in supervisor checkout:
  `target/source-point-quarter-qualification-20261010-r2-1`.
- Full calibration still needs a passing qualification, its own admission and
  enough storage: existing minimum 284,766,399,125 B, about151 GB short at
  launch before this run's writes. Fourteen worktrees retain current purpose;
  none was removed. Candidate48, predictions and all earlier evidence remain.

## Current state — October 9, 2026

- Latest qualification `source-point-qualification-20261009-r2-1` is
  QUALIFICATION_BLOCKED: 689/690 conditions validate after 12,037.171 s
  (3 h 20 min), finishing 23:16:29 UTC October 9. All 6,210 requests returned:
  2,592 fresh calls and 3,618 within-attempt aliases. Only clock-buffer falling
  35/0/3 fails, at 3.642317 and 3.013709 microamps against the unchanged
  1-microamp limit; no timeout, missing output, identity or deadline failure.
  Native and sleep helpers stopped. Automatic replay/capture reproduced all
  original states. Actual independent audit `6d409be9` and review `1ce86e57`
  verify the failure. Archive
  `2026-10-09-cell-current-source-point-qualification-r2-1` is now sealed:
  index `1c81b809`, 43,921 indexed files; final independent check `6d673a91`
  verifies exact 43,922-file coverage and unchanged original evidence.
- Read-only investigation and report-only saved replays reproduce the old pass
  and current failure at 35/0/3. Near 79.535 ps the current middle-resolution
  feature spans 1.083024 fs, exceeding the fixed 1 fs jump-estimation width;
  it retains raw samples while levels 0/2 classify a jump. The earlier passing
  qualification classified this feature as a jump at all three levels. This
  identifies the immediate comparison failure, not isolated simulator causality
  or a proven fix. No simulator, source-code, representation or gate change.
- User-approved five-case probe `source-point-five-case-probe-20261009-r2-1`
  is COMPLETE: 5/5 conditions, 45 returned requests, 39 fresh simulations and
  six same-attempt aliases in 196.319 s (3 min 16 s). It finished at
  01:20:45 UTC October 10; strict saved-data replay immediately reproduced all
  five passes. The complete quarter-charge/125 fs setting passes the new 35/0/3
  failure and the prior four points with unchanged limits and physical inputs.
  This establishes these five cases only; the earlier 690 qualification stays
  BLOCKED. No new model, full calibration or held-out references were generated.
  Guarded implementation `263af84bf` passes full checks: 1,171 Rust (22 ignored),
  Python 28 (three skipped), formatting/whitespace; three focused checks, 29
  operator guards, nine capture guards, eight seal guards and six compiled route
  refusals pass. Clean build `native-source-point-five-case-probe-build` has runner
  `b54c0af6`, verifier `bdce3be8`; all 45 decks match frozen matrix `5859656a`.
  Actual implementation review `9438f9c7`, final admission `0e3d177c`, and
  protocol `c5cf1499` bind contract `600bb247`, profile `9c0c2b7b` and actual user
  approval. Immediate preflight verified provenance, hashes, AC/open lid and disk;
  active supervision and sleep prevention continued through the real terminal.
  Evidence archive `2026-10-09-cell-current-five-case-probe-r2-1` is sealed:
  index `edf4156d`, 420 indexed files. Independent audit `08b21008` and review
  `8f828958` verify all 39 raw/deck pairs, 45 proofs, 90 streams, six aliases,
  12 sources and unchanged numerical gates. Final check `e2bd9fd1` verifies all
  421 files and original inventories. All native and sleep helpers stopped.
  Next: freeze/review the revised 690-case qualification for this complete
  setting before native admission; the five-case approval grants no replacement
  qualification or full-run scope. Handoff:
  `target/source-point-five-case-probe-20261009-r2-1` in the supervisor checkout.
  At 2026-10-10T01:29:19.920896+00:00, free space is 146,948,112,384 B. Full calibration's current
  minimum is 284,766,399,125 B, short by 137,818,286,741 B (about 138 GB).
  Accepted candidate 48, saved predictions and previous evidence are preserved.
- Qualification build/admission history: `source-point-qualification-20261009-r2-1` started at
  19:55:52 UTC (15:55 New York) under active supervision and idle-sleep prevention.
  Frozen 690 conditions = original 686 plus all four calibration-49 failure
  coordinates; 6,210 requests, 2,592 distinct decks and 3,618 within-attempt uses.
  Selected complete passing half-charge/62.5 fs setting; no gate/physical changes.
  Clean build `.worktrees/native-source-point-qualification-build` is `20b87d459`,
  runner `08bbeaea`; retained verifier `3a4e7f56`. All 6,210 exported decks and
  36 passing diagnostic overlaps verified. Actual source review `6d7ec001` and
  final admission `5a47603e` pass; frozen protocol `324d0d1d`. Ten operator guards
  and seven compiled admission refusals pass, with no native calls in the checks.
  Full checks at `399d007c8`: 1,168 Rust passed (21 ignored), Python 28 (three
  skipped), formatting/whitespace; two focused checks pass. The `20b87d459`
  followup adds only 690 to a test-only export whitelist after its real refusal;
  affected compilation/export/review pass, release bytes unchanged. No full-test
  rerun at that test-only followup is claimed. Original failed export retained.
  Fresh launch verified clean build, all 12 source/tool/READY/profile/inventory
  hashes, upstream issue/replies, unused label, AC/open lid and 192,318,885,888 B
  free > 121,332,826,112 B required. Estimate 3–4 hours; six-hour real-wall cap.
  Operator records/interprets the actual scientific terminal immediately; strict
  replay, independent evidence review and archive/seal follow completion.
  Reviewed automatic completion follow-up completed (helper review `999f0fcb`,
  binding `6192e085`): it started strict saved-data checks and exclusive capture
  immediately after the official terminal; separate sleep prevention covers the
  offline work. Nine capture and seven completion/refusal guards pass. The
  independent reviewer completed the actual evidence audit; the BLOCKED result
  is now sealed and independently verified, and cannot admit full calibration.
  Full calibration's offline 4,116-condition/37,044-request export passes:
  13,020 distinct decks, all 6,210 qualification overlaps byte-identical; no
  native/held-out references generated by that preparation. Handoff is
  `target/source-point-full-calibration-preparation-20261009`. Storage remains a
  concrete full-run blocker: existing minimum free-space requirement is
  284,766,399,125 B; 187,376,549,888 B was observed at 20:11 UTC, at least
  97,389,849,237 B short before remaining qualification writes. Final planning
  must use the new qualification and preserve or increase all existing margins.
  Handoff: `target/source-point-qualification-20261009` in the supervisor checkout.
  Amendment is on `cell-current-fast-calibration` in
  `docs/development/calibration-source-point-qualification.md`; original diagnostic
  scope remains unchanged. Qualification generates no model/held-out references.
- Earlier saved-data recovery investigation found identical MUX sample bodies
  across the three rejected arms; the partial clock failure lies near its input
  corner, without proving the original timeout cause. The resulting reviewed
  two-arm amendment uses MUX charge 4e-22/2e-22 C and clock
  auxiliary source spacing 62.5/125 fs, keeping physical corners and gates fixed.
  Ten helper checks and both compiled admission refusals pass; independent audit
  verifies all 72 decks. Proposal review `a6f5a52b` has no unresolved finding;
  contract `87835ff2`, matrix `f05bb987`. The user has authorized this amendment.
  Supervisor handoff: `target/bounded-recovery-analysis-20261009-r2-2/findings.md`;
  exact amendment: `source-point-recovery-proposal-r3/proposed-amendment.md` there.
- Previous focused native run: `source-point-quarter-20261009-r2-1` completed
  RECOVERY_DIAGNOSTIC_COMPLETE at 19:04:51 UTC (15:04 New York). Both authorized
  arms passed all four cases, all 36 requests, 30 fresh calls and six aliases each.
  Second arm took 141.534 seconds; total runner time was 283.906 seconds.
  Both focused simulator arms stopped. Their strict saved-data replays and independent
  raw/evidence review pass. Archive
  `2026-10-09-cell-current-source-point-recovery-diagnostic-r2-1` is sealed:
  656 indexed identities, index `80fabdbb`; final independent read-only check
  `f111e901` passes exact 657-file coverage.
  All 60 complete raw/deck pairs, 72 proofs, 144 streams, 12 aliases and sources
  retained; original 454 owned and 120 native files and directories preserved.
  Audit `a96dccd7`, actual review `b159d0bc`; 1,032 independent numerical checks.
  Largest real child: 28.680 seconds. Gates and physical inputs unchanged.
  First arm `source-point-half-20261009-r2-1` completed RECOVERY_DIAGNOSTIC_COMPLETE:
  all four cases validate, all 36 requests returned, 30 fresh calls, six aliases,
  142.373 seconds sleep-inclusive whole-runner time. Terminal `eb047913` retained;
  strict saved-data replay and independent evidence review both pass.
  Clean build `.worktrees/native-source-point-recovery-build` is at `407861647`;
  runner `87e2778e`, retained verifier `e3439f97`. All 72 clean exported decks
  match the reviewed matrix; 10 compiled forbidden-route checks launch no native.
  Software checks pass: 1,166 Rust (20 ignored), Python 28 (three skipped), five
  focused regressions, formatting/whitespace and 29 operator guards. Actual source
  review `a2eda9ee` and final admission `12a99ab6` approve the exact scope;
  protocol `8e06a592` binds the build, decks, reviews and actual user authorization.
  Fresh launch checks passed official issue/replies, source/tool/READY hashes,
  unused prefixes, AC/open lid and free disk above 35,366,371,328 bytes. Active
  foreground supervision recorded both scientific terminals immediately.
  Limits and physical inputs stay fixed. No qualification/full/held-out scope.
  Supervisor handoff: `target/source-point-recovery-diagnostic-20261009-r2-1`.
- Previous three-arm diagnostic: `recovery-iterations-20261009-r2-1` ended BLOCKED at
  15:29:09 UTC (11:29 New York), completing the approved fixed three-arm diagnostic.
  Baseline: zero validated, 28 returned, 30 fresh calls, 192.056 s. Voltage-half:
  one validated, 28 returned, 30 fresh calls, 190.724 s. Final iteration-limit
  arm: zero validated, 15 returned, 19 fresh calls, 65.704 s. All outcomes BLOCKED;
  no simulator or calibration remains running. Active supervision handled each
  terminal immediately. Numerical limits and physical inputs remain unchanged.
  Strict saved-data replay and independent exhaustive evidence review pass.
  Archive `2026-10-09-cell-current-bounded-recovery-diagnostic-r2-1` is sealed:
  839 indexed identities, index `c58644b4`; final independent read-only check
  `ad1b24ff` passes exact 840-file coverage. All 71 complete raws and one partial
  raw are retained; seven absent outputs are recorded explicitly. Original records
  and 79 native directories remain preserved. Audit `db360f40`, review `e964566b`.
  Tighter voltage validates clock 34/1/1, leaves mux 28/3/0 at
  1.165792 microamps and retains the 34/2/1 level-1 timeout. ITL4=1000 instead
  fails 34/2/1 level 0 with a timestep-too-small error at the first input ramp;
  its partial raw and three interrupted peers are preserved.
- Previous full calibration: `calibration-20261008-r2-49` stopped BLOCKED at
  07:03:01 UTC on October 9 (03:03 New York), after 11,983.490 s (3 h 20 min).
  Two clock-buffer switching calls exceeded the fixed 120 s timeout; two peers
  were interrupted. Event 34, slew/load 2/1, level 1 initiated cancellation.
  Runner/operator/sleep helper ended; no calibration is running.
  Terminal summary: 1,678 validated, 10 invalid, 2,428 not run; 15,138 returned
  requests, 54 failed/cancelled, 21,852 not run; 5,398 fresh native launches.
  Two completed cases also failed current-refinement gates: 28/3/0 and 34/1/1.
  No candidate library produced; shell exit 0 is not scientific success.
- Blocked calibration 49 is independently reviewed and sealed in supervisor
  archive `docs/benchmarks/results/2026-10-09-cell-current-native-calibration-r2-49`.
  All 5,394 completed raw traces (61,614,662,014 bytes) and original owned
  records retained; missing traces are not invented. Independent audit `1c0e6d36`
  and review `b0809a14` bind the actual failure. Index `38358faf` covers 109,920
  files; final independent read-only verification `e304c1d4` passes exact
  109,921-file coverage. Capture checks (eight), original seal guards (seven)
  and affected portability guards (five) pass; actual helper reviews pass.
- Strict offline saved-data replay reproduces mux 28/3/0 at 1.165792 microamps
  and clock buffer 34/1/1 at 1.489455 microamps against the fixed one-microamp
  current limit. These and both timeout coordinates (34/2/1, 34/2/2) were
  outside the qualification subset and passed in archived calibration 48.
  No sleep/wake event appears in the observed display-off-to-failure power-log
  window; retained sleep prevention remained active. Internal timeout cause
  unresolved. Monitoring gap: detached launcher saved completion but had no
  alert or agent continuation. Detached execution is not active supervision.
- The user approved the reviewed bounded diagnostic on October 9 ("i approve").
  Implementation `6137f594b` is committed, checked and independently reviewed:
  1,165 Rust passed (20 ignored), Python 28 run (three skipped), formatting and
  whitespace; four focused regressions pass. Independent implementation/security
  review `155178d6` approves the exact source. The updated operator passes 29
  synthetic guards; 15 compiled forbidden-route/review checks launch no native.
- Clean diagnostic build `.worktrees/native-bounded-recovery-build` is at
  `6137f594b`, runner `5a4745ee`. Its retained verifier `93ee5298` reproduces all
  108 approved decks exactly: four fixed conditions, three arms, 36 requests and
  30 distinct decks per arm. Every numerical gate, charge floor and physical
  input stays fixed. Protocol `bd47e6a3` binds actual build/exports/reviews and
  approval; actual final admission review `619848a3` is approved. Simulator
  pre-run estimate was 20–45 minutes with a 90-minute bound; actual runner
  durations total 448.485 s because failures stopped the arms early.
  All three diagnostic arms ended BLOCKED. Full handoff:
  `target/bounded-recovery-diagnostic-20261009` in the supervisor checkout.
  This approval grants no expanded qualification, full calibration or held-out run.
- Prerequisite `preparation-qualification-20261008-r2-3` completed
  QUALIFICATION_COMPLETE at 00:32:19 UTC on October 9 (20:32 New York,
  October 8), exit 0, in 11,919.028 s of sleep-inclusive wall time (3 h 19 min).
  All 686 conditions validated; all 6,174 requests returned, with 2,574 fresh
  native calls and 3,600 same-run uses of identical decks. No identity/deadline
  failure; stderr empty. All limits unchanged: four workers, 120 s real wall per
  child, six-hour attempt, 32 MiB raw, 256 GiB attempt.
- Qualification verification, all 24 baseline overlaps and actual independent
  exhaustive evidence review PASS. Archive
  `2026-10-08-cell-current-long-preparation-qualification-r2-3` is sealed:
  43,619 indexed identities, index `a230f000`; independent final read-only seal
  check passes exact 43,620-file coverage. Maximum child wall time: 29.147 s.
  Original measured raw/deck, proof/stream/source and timing evidence retained.
- Storage preparation completed: 46,665 verified superseded raw copies retired
  after removal manifests, recovering 114.124 GB physically; all original seals,
  retained nonraw evidence and protected runs preserved. Closed Q2/Q3 raw was
  compressed losslessly: every readable byte/hash/mode/mtime retained, no reseal.
  Reviewed narrow retirement scanner passes 20 synthetic checks; compression 10.
  Idle compiler caches removed with all identified executables/logs preserved.
  Final estimate: 184,072,903,779 B; required free: 284,766,399,125 B.
  Actual launch preflight: 285,836,726,272 B free, AC power and open lid.
- Full operator's 11 synthetic checks, affected independent code review and
  actual full measurement-contract review `8b3f7b32` pass. Version-2 binding
  `5b39f937` and fresh official issue/replies passed; frozen protocol `135c5c6a`
  binds clean `65a2af1be`, unchanged settings and sealed Q3. Full handoff:
  `target/calibration-fine-grid-long-preparation-wall-time-r2-49-handoff`.
- The sleep-inclusive timer is committed, checked and independently reviewed on
  `cell-current-fast-calibration` at `65a2af1be`. Clean measured build:
  `.worktrees/native-long-preparation-wall-time-build`, executable `fc43256a`;
  approved precision profile `6707dedb`, manifest `f318ee26`. No numerical gates,
  simulator settings or physical inputs changed. All exported decks are byte
  identical to the approved precision inputs. Final checks pass: 1,161 Rust
  tests (19 ignored), Python 28 run (three skipped), formatting and whitespace;
  five focused timer regressions and 24 synthetic operator/helper tests pass.
- Replacement fixed probe `precision-probe-20261008-r2-2` passed all nine fresh
  calls at 21:05:36 UTC, exit 0, in 63.776 s of sleep-inclusive wall time.
  Maximum child time: 27.468 s. Strict saved-trace replay and actual independent
  exhaustive evidence review pass. Archive
  `2026-10-08-cell-current-long-preparation-precision-probe-r2-2` is sealed:
  123 file identities, index `5b27d7e7`. Original probe-1 remains sealed unchanged.
- Qualification protocol `38dd3740` and actual independent contract review
  `c60adf01` bind the replacement build and sealed probe. Immediate launch checks
  verified actual AC power/open lid, pinned source/tool/READY identities, unused
  prefixes and 167.182 GB free > 120.729 GB required. The native idle-sleep
  assertion, completed verifier and calibration assertions have ended.
  Keep the Mac plugged in with its lid open throughout active work.
  Private handoff: `target/long-preparation-wall-time-20261008` in the supervisor.
- Interrupted qualification-2 finished at 19:39:04 UTC, exit 0, reporting all
  686 numerical checks passed. It CANNOT admit calibration: retained independent
  examples exceed the fixed real wall limit after host sleep. Its original
  terminal/raw/decks/proofs are preserved in the old `16929b33d` build and
  precision handoff; external resource-failure record is retained. Archive/seal
  of this noncompliant attempt remains pending. Qualification-1 remains failed,
  archived and sealed; its full raw evidence is preserved losslessly compressed.
- Next: prepare the revised 690-case qualification with the complete passing
  quarter-charge/125 fs setting, preserving all scientific limits and the required
  measurement boundary. The five-case probe is sealed and no simulator is running.
  Full calibration also requires storage readiness; candidate 48, predictions,
  original approvals and live baselines remain preserved. Held-out acceptance
  remains separate. Thirteen worktrees retain active/unfinished work or unique
  evidence; no worktree, cache, branch or raw evidence was removed at this handoff.

- Active branch: `cell-current-fast-calibration`; historical progress below is
  preserved. Current rules are in AGENTS.md. Calibration uses 4,116 conditions
  and 37,044 requests (13,020 native decks); held-out conditions remain 336.
- Previous full-calibration attempt `calibration-20261007-r2-48` completed CANDIDATE
  at 15:05 UTC on October 7, exit code 0: all 4,116 conditions validated,
  no failures; 13,020 native calls and 24,024 same-run reused calls. The frozen
  measured build remains clean at `16520b167` in its separate build worktree.
  The parent archive `2026-10-07-cell-current-native-calibration-r2-48` is sealed:
  37,044 proofs, 115,513 artifacts and 141,664 identities verified. The candidate
  model is 277,070,507 bytes, SHA `f48ed018…`; held-out accuracy is untested.
- Previous attempt `calibration-20261005-r2-47` is BLOCKED and sealed:
  1,815 validated, one timeout, 2,300 not run. All four combinational grids
  passed, including 98 clock-buffer conditions. Its retired build's executable,
  unique controls/source copies and cited branch remain retained in the parent.
- Rejected recovery profiles and probes are retained: uniform-charge and
  recipe-role replacements; 40 fs (396/398), 250 fs (12/14), 62.5 fs production
  (396/398), and 31.25 fs production at CHGTOL 4e-20 (397/398). The last failed
  71/1/5 at 1.1618 microamps against the unchanged 1 microamp limit. All 1,530
  native calls passed within bounds (maximum 19.70 seconds), with exact matches
  to all 32 earlier focused outcomes. Checked commit `032ba412` and its clean
  build, refusal checks, 1,131-test software results and reviews are retained.
- Tighter fixed EDF CHGTOL 2e-20 with 31.25 fs spacing passed all 303 native
  calls (maximum 23.27 seconds) and all 41 frozen focused cases: prior 32 union
  all ten family-71 coordinates in the unchanged 398 inventory. Worst gated
  difference was 0.904574 microamps at 71/3/3; 71/1/5 passed. Actual terminal
  hashes, sources, bounds and all metrics were independently checked.
- The [separate exact candidate](docs/development/calibration-edf-charge2e20.md),
  SHA `22a7b967`, fixes these settings for every EDF role/grid/level. Older
  profiles, other cells, physical inputs, comparison and resource limits retain
  their meaning. Both new focused software tests pass. Full checks pass: 1,133 Rust tests
  (15 ignored), 28 Python tests (three skipped), formatting and whitespace.
  Affected source/contract and helper reviews have no findings; all 18 synthetic
  handoff tests pass. Clean release/refusal checks and the fresh no-override
  production qualification passed all 398 cases and 1,530 native calls.
  Actual independent final admission and exact version-2 build/profile binding
  preceded attempt 48 under the retained standing calibration authority.
- Held-out preparation is checked on `17f295c5d`: saved all 336 candidate
  predictions (128,913,796 bytes); hashes, ordered cases and exact coordinates
  independently verified. The retained checked exporter reproduces all bytes.
  Calibration-only quantile checks give 291 pass / 128 mismatch / 1 invalid
  at closer points, and 1,467 / 1,296 / 9 on the subgrid; their spans are twice
  the final test span, so these do not establish a held-out result. A diagnostic
  null-timing classification bug is fixed with a regression; all original
  numerical values/limits are preserved. Full checks pass: 1,134 Rust tests
  (16 ignored), Python 28 run (three skipped), formatting and whitespace.
  Independent preparation/code review has no findings. New preparation archive
  `2026-10-07-cell-current-acceptance-preparation` in the parent is sealed,
  with all 357 file identities verified; original calibration is unchanged.
  See [the assessment](docs/development/acceptance-preparation.md).
- Calibration-only energy diagnosis is complete. Preparation current enters
  analysis before the cell settles: the pre-ramp component explains at least
  90% of the energy error in all 111 closer mismatches and 504/525 subgrid
  mismatches. All 3,192 reference energies/activity values and 27 selected native
  raw/deck pairs were verified; 12 analytic checks pass, replay is byte-identical.
  A scalar cubic prototype improves closer energy checks from 309 to 411/420,
  but waveform shape/peak/timing remain untested; production is unchanged.
  Independent evidence review has no remaining findings. The supervisor retains
  sealed diagnosis `2026-10-07-cell-current-interpolation-diagnosis`: 18 file
  identities verified, index `4dbbee23…`. The development note is committed
  as `5d21a142e`; production code remains `17f295c5d`.
  See [the diagnosis and proposal](docs/development/interpolation-preparation-tail.md).
- The fixed 24-case longer-preparation diagnostic is implemented on `d789c960e`:
  origin 19 ns, guard 10 ns, separate 32 MiB raw cap and 16 GiB attempt cap;
  physical input preparation and existing numerical limits are unchanged.
  Full checks passed (1,141 Rust tests, 16 ignored; Python 28, three skipped).
  Independent code/helper/admission review and actual version-2 build binding
  preceded the authorized launch of `preparation-diagnostic-20261007-r2-1`.
  It stopped BLOCKED after 26.40 seconds: four native launches, zero accepted
  invocations/cases. Two complete traces ended one floating-point step beyond
  the emitted 27 ns source endpoint; two peers were interrupted. All evidence
  is sealed in the supervisor's `2026-10-07-cell-current-long-preparation-diagnostic-r2-1`
  archive (126 identities; index `83f62afc…`), independently verified.
- The narrow reader fix passes three focused regressions and affected review:
  source lookup uses the existing timestep-capped rounding allowance only
  outside a boundary. Raw times, decks, voltage checks and numerical limits
  are unchanged. Commit `5e5d4eb9f` passes full checks: 1,144 Rust tests
  (16 ignored), Python 28 (three skipped), formatting and whitespace. Clean
  release/refusal checks and actual version-2 independent admission passed.
  Retry `preparation-diagnostic-20261007-r2-2` completed DIAGNOSTIC_COMPLETE
  at 00:15:29 UTC on October 8 (October 7 locally), in 721.85 seconds:
  all 24 cases validated, all 216 records returned, 180 native/36 reused calls,
  no failures. Frozen build `5e5d4eb9f`, executable `da86e39c…`, profile
  `d23de4f0…`. Raw verification and independent evidence checks pass:
  180 raw/deck pairs, 216 proofs/streams and 3,024 diagnostic comparisons.
  Against attempt 48, median pre-ramp activity fraction drops from 90.611%
  to 0.043505%; every selected case improves. All 216 early role-level
  diagnostics meet the unchanged explanatory current/voltage thresholds.
  The supervisor's diagnostic-2 archive is sealed and independently verified:
  1,752 identities, index `950458d7…`. The redundant build was retired after
  verifying all 1,707 scratch files, no open owner/process, and retained
  executable/branch.
  This diagnostic does not establish a rebuilt model or held-out accuracy.
  Candidate 48 and saved predictions remain preserved; native measurements
  beyond its fixed 24 cases require their separate boundary checks and authority.
- Full-grid preparation is complete on checked/reviewed `65f445d1f`. Separate
  full profile `e0754473`: all 37,044 generated decks match the diagnostic
  settings byte for byte (13,020 distinct decks); limits are unchanged except the matching 32 MiB
  raw parser/reservation cap. Frozen qualification: 686 conditions, 6,174 requests,
  2,574 distinct decks. The fully checked exporter verifies every deck/hash;
  no new native qualification/full run or held-out references were launched.
  Full checks pass: 1,147 Rust tests (17 ignored), Python 28 run (three skipped),
  formatting/whitespace; six retention-helper tests and independent review pass.
  The clean release build on `cell-current-long-preparation-calibration-build`
  has executable `695374d4`; it refuses the earlier diagnostic review record.
  Source/tool/READY-6 identities match. Private handoff:
  `target/long-preparation-full-calibration-preparation-20261007` in the supervisor.
  Superseded attempts 46/47 raw outputs (85.936 GB, 11,242 files) were removed
  only after exclusive removal manifests and full seal checks; every retained
  file and both original seals still verify. Four rejected EDF build worktrees
  were retired after owner/cleanliness/ignored-evidence checks; branches and
  exact executables are retained. Accepted calibration 48, diagnostic 2 and
  live baselines 32/37 remain preserved. Eight worktrees now remain.
  Free space is 163.8 GB; the conservative full requirement is 284.8 GB,
  leaving 121.0 GB to reclaim. The proposed qualification requires 120.7 GB
  free (distinct decks x 32 MiB plus 32 GiB); native operator/contract review and
  applicable authorization remain pending. Next: the frozen qualification,
  then a separately admitted full calibration; held-out acceptance stays unopened.

## Calibration child timeout build snapshot (historical)

This clean snapshot is the reviewed attempt-31 build plus one exact profile that
restores attempt 28 Gear-2 decks with two-worker failure collection and a
120-second calibration child limit, as approved by the user. Comparisons and all
other limits are unchanged. Full verification and exact build identities are retained
in the external operator handoff. An independent final review and checked
admission are required before native calibration. No held-out acceptance or
accuracy result is established.

## September 21, 2026: remaining-nine diagnosis

Offline replay reproduced all nine revision-12 failures. Six have strong timing
alignment leads and a seventh is borderline; 52/0/0 has a source-corner mismatch
and 55/0/2 also has a 1.255 µA one-sided jump mismatch. Exact production maxima
and mapping evidence supersede using raw unaligned maxima to locate these failures.
See [the diagnosis](docs/benchmarks/results/2026-09-21-cell-current-nine-failure-diagnosis/result.md).
Two focused saved-trace replays passed as diagnostic tests; all nine conditions
remain invalid. Temporary extra instrumentation was restored, preserving existing
edits. No native run or numerical-contract change occurred. Next: prototype an
independently defined feature timestamp and investigate the corner/jump cases,
then replay all conditions and known ringing cases before proposing a new run.

## September 21, 2026: feature-crossing timing implemented

Revision 13 is isolated behind profile `c9f0d2c8…`, adding only
`raw_feature_timing: unique_half_amplitude_crossing`. Final production replay of
all 756 retained conditions gives **751 validated, 5 invalid**, with no regressions
from revision 12's 747 passes. It recovers 65/0/1, 70/0/0, 78/0/0 and 82/0/2.
The matching prototype retains the prior 73/76 ringing rejections and the same
three exceptions. Existing profiles, all 6,804 decks and numerical limits remain
unchanged. See [the result and review](docs/benchmarks/results/2026-09-21-cell-current-feature-crossing-replay/result.md)
and [rule](docs/development/feature-crossing-timing.md).

All 35 discontinuity tests and the profile/deck/review-binding test pass.
`tools/check full` passes (`full-u7oh3n36`): 1,026 Rust tests, five ignored,
21 Python tests, formatting and whitespace. One independent software review,
including input/admission security, found no actionable or blocking issues.
No native attempt or approval record was created; changes remain uncommitted.
Pre-existing diagnostics, staged/user files, and original evidence are preserved.

Remaining: 52/0/0 (source corner), 55/0/2 (one-sided jump estimate), 70/0/1,
70/0/2 and 78/1/0 (unresolved timing/shape). The jump diagnostic identifies
contaminated finest-level side samples, but no estimator change is yet justified.
Next: resolve these five before preparing a new native calibration attempt.

## September 21, 2026: bounded subfeature timing implemented

Revision 14, profile `ef39acd1…`, recovers 70/0/1, 70/0/2 and 78/1/0 using
independently bounded raw turning points. Complete offline saved-trace replay is
**754 validated, 2 invalid**, with no regressions from revision 13. The 76-case
ringing diagnostic retains 73 rejections and the same three exceptions. Existing
profiles, 6,804 native decks and numerical limits remain unchanged. See the
[result and evidence](docs/benchmarks/results/2026-09-21-cell-current-subfeature-replay/result.md)
and [rule](docs/development/subfeature-timing.md).

`tools/check full` passes (`full-fdfzf7se`): 1,034 Rust tests passed, five ignored;
21 Python tests ran, 18 passed and three skipped; formatting and whitespace pass.
One independent software review found no actionable or blocking issues. No native
run or approval record was created; changes remain uncommitted. Pre-existing work
and original evidence are preserved.

Remaining: 52/0/0 has a 2.100 microamp smooth-current mismatch near a source corner;
55/0/2 fails the one-sided jump check (1.255 microamps in the prior diagnostic).
Both exceed unchanged 1 microamp limits. More flexible timing/transition
experiments did not establish safe fixes and were not retained. Next: investigate
reference generation or the estimator for these two discrepancies before preparing
a new native calibration attempt. Offline comparator passes do not establish
held-out accuracy or complete native calibration.

## September 21, 2026: uniform-charge candidate for the final two failures

Implemented exact provisional profile `95f407c1…`, changing only charge tolerance
to **6.25e-23 C at all three levels**. In focused native event diagnostics, all
three current pairs per condition now pass: 52/0/0 worst 0.474403 microamps;
55/0/2 worst 0.779203 microamps, with worst one-sided jump error 0.026030 microamps.
All 15 pairwise comparisons across three finer charge settings and two timesteps
pass for each condition, including independent reconstruction checks. The existing
comparator, 1 microamp limits, input waveforms and runtime resource limits remain.
See [results and review](docs/benchmarks/results/2026-09-21-cell-current-two-condition-factorial/result.md)
and [profile contract](docs/development/uniform-charge-calibration.md).

48 bounded native diagnostic invocations: 42 usable, six excluded for exceeding
the raw-file cap; compact diagnostic retries preserve every current sample.
Eight baseline numerical reproductions were exact. Original evidence and user
work were preserved, and temporary comparator instrumentation was restored.
`tools/check full` passes (`full-usn8quiq`): 1,035 Rust tests passed, five ignored;
21 Python tests ran, 18 passed and three skipped; formatting/whitespace pass.
The new test verifies all 6,804 decks change only CHGTOL and an old review cannot
admit the new profile. Independent final software review found no actionable or
blocking issues. No official approval record, acceptance run, commit or push.

The previous 754/756 offline result is unchanged. These component diagnostics do
not validate controls, signature resampling or all conditions under the candidate.
Next: prepare a clean identified build and exact independent review for this
profile, satisfy existing READY/admission requirements, then perform full native
calibration with all controls and unchanged limits. No 756/756 or held-out accuracy
claim is established yet.


## September 21, 2026: disk cleanup and full calibration launched

Recovered approximately **106 GiB**, increasing free space from about 44 GiB to
149 GiB before launch. Removed rebuildable caches and 1,986 closed-run input
snapshots verified against the canonical twelve files. Replaced 23,984 identical
historical archive copies with independent APFS clones, preserving bytes,
metadata, source, Git state, runners, central archives and original scratch.
Cleanup preservation checks passed; private records are in the parent checkout's
`target/storage-cleanup-20260921` and `target/storage-dedup-20260921`.

The user-authorized full calibration **is running**, not yet a pass/fail result:
`calibration-20260921-r2-33`, clean build commit
`22091b06840208a459b48322b376daead72b0714`, exact uniform-charge profile `95f407c1…`.
The isolated build contains the tested source bytes; release build, argument
refusal smoke checks, fresh source/storage/READY preflight and the independent
exact-build review all passed. The bound version-2 record was packaged before
launch. All 756 conditions / 6,804 invocations use two workers and unchanged
numerical and resource limits. Native dispatch was observed; no held-out run.

Operator handoff: parent checkout `target/calibration-uniform-charge-build-handoff`.
Measured checkout: sibling `native-calibration-uniform-charge-build`; do not edit
it while the run is active. Started at 22:19 UTC on September 21. Next: inspect the
terminal summary when the runner finishes, archive and verify the exact raw
results with the prepared helpers, then report actual calibration counts and any
failures. Preserve all consumed labels and existing evidence.


## September 21, 2026: attempt 33 stopped on simulator convergence

`calibration-20260921-r2-33` ended **BLOCKED** at 23:29:56 UTC after 70m22s.
Authoritative condition counts: **92 validated, 2 invalid, 662 not run**.
Invocation states: 828 returned, 2 failed, 5,974 not run. Event 10/1/0 level 0
exited with ngspice `Timestep too small` at 9.37083 ns (`v_in_s#branch`) after
1.273 seconds, not a timeout. The second invalid condition, 10/0/2 level 0,
was canceled by the runner's hard-stop handling. No numerical-failure proofs
preceded the stop. Events 52/0/0 and 55/0/2 were not reached. Disk free: ~143 GiB.

Completed evidence is archived in the parent checkout at
`docs/benchmarks/results/2026-09-21-cell-current-native-calibration-r2-33`.
Completeness verification covers 828 returned proofs, 3,246 summary artifacts,
and all 830 native directories; original scratch and previous evidence remain.
No full-calibration success or held-out accuracy is established. Next: diagnose
10/1/0 with bounded focused work before choosing a remedy and preparing a fresh,
exactly reviewed calibration attempt. Never resume or reuse attempt 33's label.


## September 22, 2026 UTC: event 10 iteration-only fix

Attempt 33's 10/1/0 timestep failure was reproduced and resolved in focused
native diagnostics by raising ITL4 from 100 to 200 at the unchanged uniform
charge tolerance. New provisional profile `850388e7…` changes only that setting;
old profiles, numerical pass limits and external runtime/resource caps remain
unchanged. Fifteen diagnostic calls reproduced the cause/alternatives; all 60
confirmation calls completed. All 27 event/control/level pairs at 200 versus 400
iterations were numerically identical, as were six old/new event baselines for
52/0/0 and 55/0/2. All 33 production current-component comparisons passed.
See [the result and retained reviews](docs/benchmarks/results/2026-09-22-cell-current-iteration-diagnostic/result.md)
and [profile rule](docs/development/uniform-charge-iterations-calibration.md).

`tools/check full` passed (`full-ebnditrh`): 1,036 Rust tests passed, five ignored;
18 Python tests passed, three skipped; formatting and whitespace passed.
Focused tests verify the sole change across all 6,804 decks, exact profile/review
binding and enforcement of the observed iteration setting. One independent final
software/evidence review found no actionable or blocking findings. Existing
warnings remain. Source, original evidence and unrelated work are preserved;
changes are uncommitted.

This is solver/current-component evidence, not complete condition validation,
signature-resampling success or a full 756-condition result. Attempt 33 remains
BLOCKED (92 validated, 2 invalid, 662 not run); its label/evidence stay immutable.
Next: prepare a clean identified build and exact independent native admission
review, recheck readiness and free-space prerequisites, then run a fresh full
calibration label. No further official calibration or held-out run was launched.


## September 22, 2026 UTC: attempt 34 stopped on simulator convergence

`calibration-20260922-r2-34` (profile `850388e7…`, uniform charge plus ITL4 200,
clean build `51cbdba6…`, runner `47d92a97…`) ended **BLOCKED** at 04:46:41 UTC after
73m37s: **96 validated, 2 invalid, 658 not run**; invocations 864 returned, 2 failed,
5,938 not run. Event 10/2/0 level 0 hit ngspice `Timestep too small` at 8.75 ns
(`v_in_s#branch`, 1.206 s, not a timeout); 10/2/1 was canceled by the runner. ITL4 200
fixed attempt 33's blocker: 10/1/0 and all event-10 slew 0/1 conditions validated.
52/0/0 and 55/0/2 were not reached. Archived and sealed at parent
`docs/benchmarks/results/2026-09-22-cell-current-native-calibration-r2-34` (5,148
identities, completeness verified). Operator handoff: parent
`target/calibration-uniform-charge-iterations-build-handoff`. A first runner that
embedded this tree's path (`9c3a0ad8…`) was caught by review and never launched.
The npm and uv download caches were cleared (user approved) to meet the free-space
preflight. Next: diagnose 10/2/0 with bounded focused native diagnostics before a
new label. Never reuse attempt 34's label.

## September 22, 2026 UTC: event 10 all-slew diagnostic

Local bounded diagnostic `target/event10-all-slews/` (no label): 243 calls on all 81
event-10 decks at uniform CHGTOL 6.25e-23. ITL4=200 fails only 10/2/0 level 0
(reproduces attempt 34); ITL4=400 and 1000 complete all 81, with numeric output
identical to ITL4=200 and to attempt 34 wherever both completed. Next: user decision
on a level-0 crash screen of the other events at ITL4=400 before a new profile/run.

Level-0 screen of all 2,268 level-0 decks at ITL4=400 (`target/level0-screen-itl400/`):
2,267 complete; only 18/2/0 fails (same `v_in_s` pattern). Event 18 completes all 81
decks at ITL4 1000/2000 and 18/2/0 at 600+; outputs identical across limits. Candidate:
ITL4=1000 (new profile needed). Levels 1-2 of other events not screened. The screen
raws use about 41 GB; free them before the next full run's 159.5 GB preflight.

## September 22, 2026 UTC: ITL4=1000 profile and attempt 35 launched

User approved. New profile `ed5cfded…` (uniform CHGTOL 6.25e-23, ITL4 1000), bound like
the 200 profile, with test `uniform_charge_iterations_1000_profile_changes_only_iteration_allowance`
and doc `docs/development/uniform-charge-iterations-1000-calibration.md`. Diagnostic record:
`docs/benchmarks/results/2026-09-22-cell-current-level0-iteration-screen/`. `tools/check full`
passed (`full-_kzb0zal`: 1,037 Rust passed, 5 ignored; 21 Python; fmt/whitespace).
Clean build `8e60e46e72e37bcfccede5c9a0a273d4d7e63a45` (fresh target; runner
`f4aab8ed…`), independent review approved, preflights passed. **Running:**
`calibration-20260922-r2-35`. Handoff: parent
`target/calibration-uniform-charge-iterations-1000-build-handoff`; measured checkout
`.worktrees/native-calibration-uniform-charge-iterations-1000-build` (do not edit).
Caches cleared with user approval for space: npm/npx, uv, Xcode DeviceSupport/DerivedData,
Hugging Face, Swift packages, Arc/JetBrains/Playwright. Next: archive, write result.md,
seal, report counts. Never reuse the label.

## September 23, 2026 UTC: attempt 35 interrupted, attempt 36 running

Attempt 35 (`calibration-20260922-r2-35`) reached 344 validated conditions, 3,124 returned
calls, no convergence/numerical failure (events 10 and 18 complete), then stopped BLOCKED
at 00:00 UTC on a code-identity measurement failure about 30 s after the agent host app
restarted and killed its launcher; the checkout was verified unchanged. Archived and sealed:
parent `docs/benchmarks/results/2026-09-22-cell-current-native-calibration-r2-35`.
Per the user ("just restart the test"), `calibration-20260923-r2-36` started 00:05 UTC with
the same build `8e60e46e…`, runner `f4aab8ed…` and review record, launched detached
(`launch-detached.py`, own session). User-approved free-space rule: 2x measured per-call
footprint (7,646,083 bytes) plus 8 GiB reserve, about 112.7 GB, instead of the worst case.
Handoff: parent `target/calibration-uniform-charge-iterations-1000-r2-36-handoff`.
Next: archive, write result.md, seal, report counts. Never reuse labels 33-36.

## September 23, 2026 UTC: attempt 36 result

`calibration-20260923-r2-36` completed 18:02 UTC: **BLOCKED, 751 validated, 5 invalid**,
all 6,804 calls returned (no crash/timeout). Invalid: 13/0/2, 35/0/1, 42/0/0, 64/0/2,
81/1/0 (refinement: smooth, jump-amplitude or one-sided jump differences over budget).
All five validated in attempt 32 (CHGTOL 5e-22/5e-22/2.5e-22); revision-14 replay of
attempt 32 failed only 52/0/0 and 55/0/2, which now pass. So uniform CHGTOL trades 2
failures for 5. Archived and sealed at parent
`docs/benchmarks/results/2026-09-23-cell-current-native-calibration-r2-36`. Attempt 35's
result.md wrongly said 0 numerically invalid (actually 13/0/2, 35/0/1); see
`2026-09-22-cell-current-native-calibration-r2-35-result-correction.md`. Numerical
failures appear only in case records, not failure files. Next: user decision; offline
replay of the five to get error sizes before choosing a remedy.

Attempt 36 five-failure replay (`target/attempt36-five-replay/result.md`): new-setting
errors 1.02-1.71 µA vs 1 µA limit; the same conditions under attempt 32's looser charge
tolerance pass with 0.07-0.85 µA worst. Next: user decision on a charge-tolerance sweep
of the 7 key conditions or another remedy.

Charge sweep (`target/charge-sweep/result.md`): on the 7 key conditions, uniform CHGTOL
5e-22 passes all seven (worst 0.89 µA); 1.25e-22 and 2.5e-22 each fail one or two; 6.25e-23
fails five. Test-only `POWERSCOPE_REPLAY_CHARGE_OVERRIDE` added to process.rs/saved_replay.rs
(uncommitted, not yet run through the full suite). Next: user decision on prescreening all
conditions under uniform 5e-22 before a profile/build/official run.

Uniform 5e-22 prescreen (`target/uniform5e22-prescreen/result.md`): attempt-32 levels 0-1
plus re-simulated level 2 at 5e-22 (ITL4 100) replay **756/756 validated** (closest 0.999 µA
at 18/0/1; 22 above 0.9 µA). Predicted, not official. Next: user decision on a bound
uniform-5e-22 profile (subfeature profile + level-2 CHGTOL 5e-22), checks, build, review
and official run; free space (~97 GB) is below the 112.7 GB launch rule.

## September 24, 2026 UTC: uniform 5e-22 profile, attempt 37 running

New profile `bf58a418…` (charge [5e-22]*3, ITL4 100) with test
`uniform_charge_5e22_profile_raises_only_the_finest_charge_tolerance`, doc
`docs/development/uniform-charge-5e22-calibration.md` and diagnostic record
`docs/benchmarks/results/2026-09-23-cell-current-uniform-charge-5e22-prescreen/`.
`tools/check full` passed (`full-yt5v4dqr`: 1,038 Rust, 5 ignored; 21 Python).
Clean build `c13585d61433fa0be8cb3ae1ad676374fd8c70dc` (runner `4c2f2245…`), independent
review approved (0.999 µA margin at 18/0/1 noted). Free-space rule 1.5x measured
(user-approved). `calibration-20260924-r2-37` launched detached ~01:28 UTC. Handoff: parent
`target/calibration-uniform-charge-5e22-r2-37-handoff`. Check case records (not only
failure files) for numerical failures. Next: archive, result.md, seal, report counts.

## September 25, 2026 UTC: attempt 37 CANDIDATE 756/756

`calibration-20260924-r2-37` completed 00:54 UTC: **CANDIDATE, 756 validated, 0 invalid**,
6,804 calls returned, library 53,193,355 bytes (SHA `7ef3b6a1…`). Every condition's
worst difference is bit-identical to the prescreen prediction; closest margin 0.9993 µA
(18/0/1). Archived and sealed at parent
`docs/benchmarks/results/2026-09-24-cell-current-native-calibration-r2-37`. No accuracy
claim: held-out acceptance (Task 9 software, frozen contract, independent review, user
approval, single run) is next and not yet implemented. Dev-tree changes (5e-22 profile,
charge replay override, tests, docs) remain uncommitted.

## September 25, 2026: acceptance workflow integrated

Branch `cell-current-acceptance-integration` (worktree `.worktrees/acceptance-integration`,
local only) = calibrated commit `caab88745` + the September 9 synthetic acceptance
prototype (commit `93142f809`). `tools/check full` passed (`full-8d7qgoci`: 1,052 Rust,
5 ignored; 21 Python). Needs the untracked source-candidate link and the two R3 files
copied in, as the development worktree does. The accept command is still guarded and the
discontinuous model is still rejected by the legacy metric contract.
Next: draft the acceptance amendment (how discontinuous predictions are compared) and the
numerical contract for user decision; then native wiring, review, user approval, one run.

## September 25, 2026: evidence retention change and disk cleanup

User-approved rule change (AGENTS.md): raw simulator outputs of superseded attempts may be
removed after writing `raw-removal-manifest.json` (path, size, SHA-256) in the archive.
Applied to 40 archived attempts (45,732 raw files, ~230 GB) and their scratch copies; attempts
37 (accepted calibration) and 32 (baseline) keep all 6,804 raw traces each. Free space went
from ~125 GB to 369 GB. Earlier the same day: duplicated worktree files were re-cloned, and
~40 GB of rebuildable build folders/caches outside the project were cleared.

## Option 3 handoff: finer-grid proposal awaiting design approval

Read the integration guidance, current inventory/model and calibration-only prototype.
Proposed a uniform 7 × 7 grid plus quantile blending in
[finer-grid-proposal.md](docs/development/acceptance-contract/finer-grid-proposal.md):
4,116 conditions / 37,044 invocations for a complete fresh run, approximately
82 awake hours and 283 GB. The unchanged free-space rule requires ~433 GB;
~369 GB is available, so native launch is not currently admissible. A nonuniform
5 × 5 fallback costs ~42 hours / 145 GB, with a ~225 GB free-space threshold.
Verified both proposed grids retain the original physical coordinates and avoid
all held-out axis coordinates for all five cells; proposal link/whitespace checks
passed. Only proposal/status documentation changed; no code, native simulations,
held-out data, cleanup or approval records were created. Existing untracked files
were preserved. Next: user selects/approves the grid amendment; then implement
with synthetic tests and calibration-only verification. Exact calibration-run
approval and frozen acceptance-contract approval remain separate later steps.

## Storage handoff: user-authorized Docker cleanup complete

Deleted the local `intern` and `tokonoma` kind clusters, five user-declared
unneeded stopped containers, their six associated Docker volumes, and six
unused images belonging to those workloads. Verified no containers remain and
all six targeted volumes are absent. The pinned OpenROAD image is unchanged;
unrelated volumes and Droop evidence were not removed. No host directories were
explicitly deleted. Docker volume cleanup completed successfully after about
ten minutes. Free space increased by ~50.4 GB to ~419.8 GB, still ~13.6 GB below
the estimated 433.45 GB full 7 × 7 preflight threshold, before preparation growth.
Next storage candidate: the calibration-analysis prescreen contains ~34.9 GB of
repeated Liberty/SPICE input copies. Check existing APFS sharing and exact hashes
before proposing deduplication; reported sizes are not guaranteed recoverable
space. No further cleanup or native run was launched.

## Storage handoff: installer and simulator cleanup complete

With user approval, removed the macOS Sonoma installer, iOS 26.2 simulator
runtime and its dyld caches. Used simctl for the simulator and macOS administrator
authentication for the installer. A second, already-deleted temporary Sonoma
image remained mounted and retained its blocks; normal hdiutil detach succeeded
after checking for installer processes and open files. Verified the installer,
runtime and installer mount are absent; Xcode remains installed. Recovered
~26.0 GB, bringing free space to ~445.7 GB: ~12.3 GB above the current estimated
433.45 GB full 7 × 7 preflight requirement. Recheck after build preparation;
this is storage readiness only, not native-run approval. Next: continue the
finer-grid design/implementation decision and preserve the later exact-build
review and separate calibration-run approval.

## September 25, 2026 UTC: option 3 (7 × 7 grid + quantile) implemented

Implemented [fine-grid-calibration.md](docs/development/fine-grid-calibration.md)
as directed: new exact manifest `f318ee26…` (grid selector; 37,044 calls,
1,111,320 s wall ceiling, 768 GiB storage) and profile `9c029cf7…` (attempt-37
profile rebound; no setting changes). Inventory 4,116 conditions (3,360 new),
held-out 336 unchanged and disjoint; frozen coordinate hash `9a2b5b34…`.
Model format 3 (7 × 7, activity-quantile blending); formats 1/2 unchanged.
Found and fixed an aggregate limit: the 8 MiB summary cap would reject a
37,044-call summary (~29 MB); the 7 × 7 summary alone gets 48 MiB, prepaid.
Offline: Rust diagnostics reproduce the prototype on attempt 37 exactly
(73/420 pointwise, 114/420 quantile). No native run, held-out data, cleanup
or approval record was created. Next: saved-trace replay result, full checks,
clean build, independent review, version-2 record, preflight, user approval.

## September 25, 2026 UTC: fine-grid launch preparation complete

Resumed from Opus's final commit `090f850e0`. Verified the completed offline
record (756/756 shared-coordinate replays) and final `full-cyihul_b` logs:
1,075 Rust tests passed, seven ignored, 21 Python tests passed; formatting and
whitespace passed. The idle-gap upward-rounding defect from the first review
is fixed, with both new regressions passing. The retained 420-point diagnostic
counts predate that fix; they are not a new-grid accuracy result.

Independent follow-up approved the clean exact build at `090f850e0`, runner
`a7614b82…` (2,943,408 bytes), manifest `f318ee26…`, profile `9c029cf7…`.
Packaged the actual review with the build's `tools/review-record` as version 2.
Finished the archive/seal/preflight helpers using unchanged attempt-37 archive
primitives; the same reviewer approved the operator additions. Fresh APFS
copy probe, archive failure-case test and operator syntax checks passed.
Retain the operator addendum in the eventual archive before sealing.

The first preparation preflight failed only on storage (429.2 GB free versus
433.519 GB required). Removed 6.4 GB of disposable integration-checkout Cargo
output (`target/debug`, `target/quantile-check`); kept logs, diagnostics, release
runner, all source and evidence. Fresh preparation preflight passed with about
435.6 GB free. Recheck this small margin immediately before launch.

Operator package and exact launch instructions are in the original checkout's
`target/calibration-fine-grid-r2-38-handoff/README.md`. Proposed unused label:
`calibration-20260925-r2-38`. No approval-label file, native attempt, simulator
run or held-out reference was created. Next: explicit user approval of this
37,044-call, roughly 82-awake-hour calibration; then recheck identity/storage,
refresh upstream provenance, record actual authorization, run the fresh archive
preflight and launch detached. Held-out acceptance remains separately guarded.

## September 25, 2026 UTC: bounded new-grid pilot passed

User approved the proposed 12-condition / 108-simulation pilot with a one-awake-hour
cap. Ran all 108 calls detached using two workers, canonical fine-grid decks,
unchanged profile settings, pinned ngspice and fresh unchanged upstream provenance.
All 12 new conditions across the five cells passed production trace, control and
refinement checks in 473.991 awake seconds (7.90 minutes). No crash or resource
failure; native output 837,489,209 bytes. No held-out point was generated.

Retained full evidence and a hash index in
[the pilot archive](docs/benchmarks/results/2026-09-25-cell-current-fine-grid-pilot/README.md).
All frozen input and 108 output identities were rechecked. Added a test-only,
ignored canonical-deck exporter and same-grid saved-replay mode; the focused
index-mapping regression, five fake-process bound checks, formatting and whitespace
checks passed. Production source and the reviewed clean build are unchanged.

The tightest checked event-current comparison was 0.925533 µA versus 1 µA (event 55).
Event 81 passed via the pinned profile's existing one-sided discontinuity handling;
its raw pointwise maxima exceeded 1 µA, but checked smooth differences were below
0.227 µA. No limit or comparison rule was changed. This deliberate stress sample
does not predict full-run success or model accuracy; 3,348 new points remain
untested. Recommend proceeding with the full calibration, subject to its separate
explicit user approval and fresh launch preflights. Official label
`calibration-20260925-r2-38` remains unused. About 434.3 GB remains free versus the
433.519 GB threshold; recheck this narrow margin immediately before launch.

## September 25, 2026 UTC: official fine-grid calibration launched

User explicitly approved the full run with “ok go” after the pilot report.
Attempt `calibration-20260925-r2-38` started at **13:44:01 UTC** (09:44 EDT),
using the unchanged reviewed clean build `090f850e0`, runner `a7614b82…`,
manifest `f318ee26…` and profile `9c029cf7…`. Scope: 4,116 conditions,
37,044 calls, two workers, estimated 82 awake hours. Held-out acceptance is
not authorized by this approval.

The first fresh preflight found 432.7 GB free, below 433.519 GB. Removed only
the original checkout's disposable `target/debug/{incremental,deps,build,.fingerprint}`
compiler outputs, reclaiming 1.04 GB; retained top-level debug files, the reviewed
release runner and all evidence. Cleanup record is in the operator handoff.
The repeated identity/storage preflight passed at about 433.7 GB. Fresh upstream
issue/replies were unchanged; the authorized archive-copy preflight passed.
Actual authorization and prerequisite records are retained with the attempt.

Detached launcher PID 77399 is reparented to PID 1; runner PID 77423 and idle-sleep
helper PID 77424 were confirmed active. At 13:45:32 UTC, 18 of 37,044 native
directories had been reserved, stderr was empty and no completion record existed.
This is dispatch progress, not a claim that conditions have validated.

Operator handoff: original checkout's `target/calibration-fine-grid-r2-38-handoff/`.
Run its `progress.py` from the original checkout root. Do not relaunch this consumed
label, change the measured build or send SIGSTOP. Keep the laptop plugged in;
lid sleep can pause progress. Next: check `runner-completion.json` and final case
records (including `reference: null`), then archive, retain the operator review,
seal once, and run the calibration-only interpolation diagnostics.

## September 26, 2026 UTC: attempt 38 stopped BLOCKED

Status inspection at 17:52 UTC found the runner had stopped September 25 at
16:52 UTC (12:52 EDT), after 11,278.744 seconds, about 3 h 8 min. The summary
outcome is `blocked`, category `process`, stage `request`; no library was
produced. The CLI exit code is 0 despite the scientific BLOCKED outcome, so
completion/exit status alone must not be reported as success.

2,290 invocations returned; one native call failed and the sibling worker was
cancelled, for 2,292 dispatched calls of 37,044. Final cases: 254 validated,
2 invalid/incomplete and 3,860 not run. The originating failure is event 5,
slew index 1, load index 3, level 2: ngspice exited 1 with `TRAN: Timestep too
small` near 9.78472 ns at `v_in_b#branch`. The sibling at load index 2 was
terminated by the runner with SIGTERM; its process record explicitly marks it
interrupted, not timed out. This was a simulator failure, not a sleep pause.

The original scratch evidence and operator records remain intact; no restart,
new simulation, settings change or held-out reference was generated during
this status check. Free disk space was about 418.2 GB. Next: archive and seal
the blocked attempt using the prepared helpers, diagnose the saved failing
deck, and prepare any justified correction before a separately approved rerun.
There is no complete fine-grid library for interpolation diagnostics yet.

## September 26, 2026 UTC: attempt-38 failure diagnosed

User requested “ok diagnose.” Preserved and sealed attempt 38 in the original
checkout's `docs/benchmarks/results/2026-09-25-cell-current-native-calibration-r2-38/`;
archive validation checked 2,290 returned proofs and 10,992 summary artifacts.
Included the actual BLOCKED narrative and independent operator-review addendum.

Ran a separately frozen 12-call local diagnostic (two workers, 120 s per child,
ten-awake-minute cap, unchanged scientific limits) in 17.48 awake seconds with
108.6 MB of native output and no resource failures. The failed 5/1/3 level-2
deck fails identically at ITL4=100 twice and at 200; all three numerical payloads
exactly match the official partial trace. At 400, 1000, 2000 and 5000 it completes,
and all four full numerical arrays are identical. Only the ITL4 token changed.

The cancelled load-2 neighbor completes at both 100 and 1000 with identical
arrays. The failed point's completed levels 0/1 and a successful load-1 level-2
neighbor retain their exact original arrays at ITL4=1000. The failure stops at
the input ramp's starting corner; its requested step is below one representable
time increment. This strongly supports an insufficient nonlinear iteration
allowance at that corner; internal solver iterations were not instrumented.

Sealed diagnostic: original checkout's
`docs/benchmarks/results/2026-09-26-cell-current-fine-grid-failure-diagnosis/result.md`.
Retained every deck, raw trace, stream, input/output identity and comparison.
Five fake-process bounds checks passed; input/output and archive hashes verified.
No production code/profile, measured build, previous evidence or held-out inputs
changed. No official rerun launched.

Recommended candidate: fixed ITL4=1000 at all three levels, retaining CHGTOL=5e-22
and all other settings. This is a proposal, not a newly approved official profile.
Before a new full run: validate complete affected event/control/refinement cases
and nearby new points, implement exact profile bindings/tests, complete the clean
build and independent review, and obtain separate run approval. Native completion
and array identity alone do not establish full-grid numerical or model accuracy.


## September 26, 2026 UTC: ITL4=1000 correction applied and reviewed

User approved the correction with “ok apply it.” Implementation commit
`505820eb115a74fb0431a185f067786141c337eb` adds the exact fine-grid profile
`reference-profile-r2-calibration-fine-grid-iterations-1000-provisional.json`
(SHA-256 `4cec578e790115fb1f4114b1a8843dd5ecf431285769927d5f79d210597e1f51`).
Only the nonlinear iteration allowance changes from 100 to 1000 at every level;
all grid points, other settings, numerical limits and resource bounds remain.
The regression compares all 37,044 decks and rejects altered profile/settings
and stale review bindings. Same-grid saved replay remains test-only.

Full checks passed: 1,077 Rust tests (eight ignored), 18 Python tests (three
skipped), formatting and whitespace. Logs: `target/check-logs/full-rwarr7n_`.
A frozen local complete-condition validation passed all 12 selected conditions
and 108 native simulations in 6.05 awake minutes, including the previous failure
and its neighbors. All 45 arrays overlapping the prior pilot are identical.
Full raw evidence is sealed in the original checkout's
`docs/benchmarks/results/2026-09-26-cell-current-fine-grid-iterations-1000-validation/`.
Its report initially misstated the Python count; the adjacent
`2026-09-26-cell-current-fine-grid-iterations-1000-validation-test-count-correction.md`
records 18 passed / three skipped without editing or resealing evidence.
This selected validation does not establish full-grid convergence or accuracy.

Fresh clean build: `.worktrees/native-calibration-fine-grid-iterations-1000-build`
in the original checkout, same commit, runner SHA-256
`69f631b8ac6b90932a9a65639b3181e2cb42fc8bc0180f528cabe811fee3927a`
(2,958,528 bytes). Independent exact-build/code/operator review approved with no
substantive finding. Actual review and packaged version-2 record are in the
original checkout's `target/calibration-fine-grid-iterations-1000-r2-39-handoff/`.
The preparatory APFS archive-copy check passed. Identity/source/tool/readiness
and unused-label checks passed; storage failed at 19:23 UTC: 413,323,571,200 bytes
free against 433,519,291,434 required, a 20.196 GB deficit.

No full calibration or held-out run is running or newly authorized. Attempt 38
remains BLOCKED and sealed. Next: recover sufficient disk space without removing
protected evidence, obtain separate full-run approval, refresh provenance and all
launch preflights, then use the detached launcher with a new unused attempt label.
The proposed `calibration-20260926-r2-39` label remains unused. Keep the laptop
plugged in during the eventual run; lid sleep extends calendar time.


## September 26, 2026 UTC: corrected full calibration launched

User explicitly approved with “ok proceed with the full run.” New attempt
`calibration-20260926-r2-39` started at **19:48:22 UTC (15:48 EDT)** using reviewed
commit `505820eb…`, runner `69f631b8…`, manifest `f318ee26…`, and fixed-ITL4=1000
profile `4cec578e…`. Scope remains 4,116 conditions, up to 37,044 native calls,
two workers and approximately 82 awake hours. Held-out acceptance is not included.

Recovered about 24 GB by removing 1,551 dead-owner input snapshots only after
verifying each contained exactly the 12 canonical source files with matching
SHA-256. Per-file identities and no-follow cleanup records are retained in the
handoff's `storage-preparation/`. Simulation evidence, original sources and build
outputs were preserved. Fresh storage/identity preflight passed at 437.4 GB free
versus 433.519 GB required. Fresh upstream issue/replies were unchanged, and the
authorized archive-copy check passed. Actual authorization and prerequisite
records are retained with the attempt.

Detached operator PID 7899 is reparented to PID 1; runner PID 7920 and idle-sleep
helper PID 7921 were confirmed active. At 19:48:27 UTC, two of 37,044 native call
directories were reserved, stderr was empty and no completion record existed.
This is dispatch progress, not a claim of validated conditions. The laptop was
on battery at preparation; the user was reminded to plug it in. Lid sleep pauses
progress and extends calendar time.

Operator handoff: original checkout's
`target/calibration-fine-grid-iterations-1000-r2-39-handoff/`. Run its `progress.py`
from that checkout root. Do not relaunch the consumed label, edit the measured
build or send SIGSTOP. Next: inspect completion and terminal case records
(including `reference: null`), archive and seal once, then run calibration-only
interpolation diagnostics if the full library is a candidate. Attempt 38 stays
BLOCKED and sealed.


## September 26, 2026 UTC: persistent Mac run alerts installed

User requested automatic stop/success alerts and selected alerts on this Mac.
Installed separate LaunchAgent `local.droop.calibration-r2-39-watch` with a
60-second interval and login startup. It observes attempt 39 read-only, matches
runner PID plus start/command identity, waits two absent/completed checks, and
alerts with sound and a persistent Acknowledge dialog. It distinguishes exit-zero
BLOCKED from CANDIDATE and verifies all 4,116 case records before claiming a
candidate. Missing or unreadable results alert rather than silently succeeding.
It never restarts or signals the run. The measured build is unchanged.

Nine synthetic observer tests passed; all Python checks passed (27 passed,
three skipped). Independent review approved. Actual LaunchAgent test alert was
acknowledged at 21:48:19 UTC. Deployed files and check/alert state live in the user's
`Library/Application Support/Droop Run Monitor/calibration-20260926-r2-39/`.
Operational details and limitations: `docs/development/calibration-monitor.md`.
The original handoff contains `monitor-verification.json`.

The monitor survives closing this chat and resumes after login. Sleep/off/logout
postpones checks until wake/login. It detects termination, not an indefinitely
hung live process. After a terminal alert is acknowledged it becomes inactive.
Next: on the actual terminal alert, inspect outcome/cases and archive evidence;
held-out acceptance still needs its separate frozen contract and approval.


Monitor setup correction: the temporary `launchctl submit` test job restarted
and repeated its dialog after acknowledgement. User reported this; removed that
specific test job and confirmed no alert processes remained. Added persisted
acknowledgement guards for the test and monitoring-error alerts, with regression
tests. All Python checks now pass (29 passed, three skipped; 11 observer tests).
Deployed the correction atomically. The real 60-second observer and calibration
were unaffected. No further interactive test alerts will be sent.


## September 26, 2026 UTC: attempt 39 stopped BLOCKED; real alert delivered

Status check at 22:06 UTC found completion at 21:54:58 UTC (17:54 EDT), after
7,595.6 seconds (2 h 6 min). Outcome BLOCKED, process/request, despite CLI exit 0.
2,412 calls returned, two failed/cancelled and 34,630 not run. Cases: 268 validated,
two invalid and 3,846 not run. No complete candidate library was produced.
The originating failure is event 5, slew index 3, load index 2, level 0: ngspice
reports timestep too small at 9.37083 ns, node v_in_b#branch. Its observed ITL4 is
1000. The concurrent load-3 invocation was cancelled. This is a different point
from attempt 38, so the selected pilot did not establish full-grid convergence.

The Mac monitor detected the failure at 21:56:00 UTC and recorded acknowledgement
at 21:56:14 UTC. This was the real failure alert, after removal of the repeating
test job. Monitor logs are empty and the terminal alert is deduplicated. No runner
or sleep-helper process remains. About 419.9 GB free; laptop on AC power.

Evidence is intact in the measured build's scratch and operator handoff. No
restart, settings change or new simulator execution during this status check.
Next: archive and seal this blocked attempt, inspect the new failing point before
proposing any further change or separately approved full rerun.


## September 26, 2026 UTC: attempt-39 failure diagnosed

User requested “ok diagnose.” Archived and sealed attempt 39 with 16,257
identities, 2,412 returned proofs and 11,358 summary artifacts verified. Retained
all raw evidence; no measured tree or previous archive changed.

Two frozen local batches (24 calls total, two workers, ten-awake-minute cap each,
120-second child cap) completed in 14.12 awake seconds, retaining 66.09 MB raw.
No resource failures. The original failure reproduces exactly; all tested ITL4
values from 100 through 20,000 fail with the same 38,540-sample partial array.
Both the cancelled load-3 neighbor and successful load-1 neighbor complete with
identical arrays at ITL4=1000 and 20000. Thus another iteration increase is not a
supported remedy for the new point.

Single-deck sensitivity probes complete with half/quarter timestep, first-order
Gear, trapezoidal integration, tighter charge tolerance (2.5e-22), removal of
auxiliary corner knots, or guard spacing widened from 5 fs to 10 fs. Tightened
voltage tolerance and ±one floating-point increment at the ramp start still
fail. Evidence points to numerical stepping sensitivity at the input ramp's
initial corner; internal solver failure was not instrumented. Completion of
these modified event decks does not establish full-condition refinement or
model accuracy, and none is an approved replacement profile.

Five fake-process bound tests passed; all frozen input/output hashes and raw
array consistency checks passed. Sealed diagnostic in the original checkout:
`docs/benchmarks/results/2026-09-26-cell-current-fine-grid-attempt39-diagnosis/`.
Detailed outcomes and limitations are in its `result.md` and `verification.json`.
No official rerun or held-out data generated. Next recommendation: screen a
uniform corner-guard adjustment in a small complete-condition pilot, with a
smaller-timestep fallback, including both historical failures and tight-margin
cases, before selecting a profile and requesting a separately approved full run.


## September 26, 2026 UTC: uniform 10 fs corner pilot passed

User approved the recommended complete-condition pilot with “ok go.” Added a
scoped, thread-local, test-only corner-spacing override to canonical deck export
and saved replay. It records 1e-14 s in every exported row and checked result;
default production remains 5 fs, with no official profile or measured-tree edit.
Eleven deck tests passed, including source-waveform preservation and reset of
original bytes. Five fake-process bound tests and Python checks passed (30 passed,
three skipped), formatting/whitespace clean. Independent review found no blocker.

Frozen 12 conditions / 108 calls at uniform 10 fs spacing, ITL4=1000, otherwise
unchanged profile/limits. Included both failures 5/3/2 and 5/1/3, five NAND
neighbors, and difficult points 35/5/6, 55/1/5, 81/4/1, 10/5/1, 18/5/1. Detached
pilot ran 22:21:23–22:26:44 UTC in 319.544 awake seconds: **12/12 validated,
108/108 simulations completed**, no resource or process failures. All event
comparisons used raw full-window checks; maximum checked current difference was
0.960251 µA versus 1 µA at 55/1/5. No limit was loosened. No smaller-step fallback
was needed for this selected pilot. These results do not establish full-grid
convergence or held-out/model accuracy.

All frozen inputs and 108 output hashes verified. Full evidence sealed with
2,230 identities in the original checkout's
`docs/benchmarks/results/2026-09-26-cell-current-guard10fs-pilot/`.
Operator directory: `target/fine-grid-guard10fs-pilot-20260926/`.
The pilot Mac monitor (`local.droop.guard10fs-pilot-watch`) delivered its real
success alert at 22:28:25 UTC; acknowledgement recorded at 22:28:33 UTC. Terminal
acknowledgement prevents repetition; no new test dialog was sent.

The full calibration remains stopped. Recommended next: adopt the uniform 10 fs
candidate through an exact profile binding and tested production renderer, then
prepare the clean reviewed build, recheck resources/provenance and obtain explicit
approval of the new official run. Pilot approval did not authorize that launch;
held-out generation remains separately gated.


## September 26, 2026 UTC: production 10 fs profile implemented and verified

User said “Okay, continue” after the successful pilot. Added exact profile
`reference-profile-r2-calibration-fine-grid-guard10fs-provisional.json`, SHA-256
`511209026affbaab8f1aac43f1ad92790ab958d92122a46a1c3dd8b351c8fcc9`.
Only the new optional `breakpoint_guard_s: 1e-14` field is added to the existing
ITL4=1000 profile. Exact-hash bindings preserve every other behaviour and budget;
older profiles retain 5 fs. The renderer selects the bound spacing; test-only
overrides remain unavailable to non-test runners.

Regression compares all 37,044 production decks to the pilot renderer, checks
unchanged non-source lines/settings, and rejects altered profile bytes/settings
and old review bindings. The 12 saved pilot conditions all pass under the new
production profile without any diagnostic override, requiring no new simulator
calls. Full checks passed: 1,079 Rust tests, eight ignored; 30 Python passed,
three skipped; formatting/whitespace clean. Logs: `target/check-logs/full-snxitbhs`.

Prepared operator scripts under the original checkout's
`target/calibration-fine-grid-guard10fs-r2-40-handoff/`, including production replay,
verification records and the Mac monitor installer for the eventual launch.
No new attempt label or run authorization file exists. Next: commit the reviewed
candidate for a fresh clean build at `.worktrees/native-calibration-fine-grid-guard10fs-build`,
independent exact-build review/version-2 record, fresh preflights and separate
launch approval. Full calibration and held-out generation remain stopped.


## September 26, 2026 UTC: clean 10 fs build reviewed; storage blocks launch

Committed candidate `a04a7f93b9aed3b979ea586118c4174e89453ba0` and created fresh
clean build `.worktrees/native-calibration-fine-grid-guard10fs-build` with its own
release target. Runner SHA-256
`141bbc7959bebe465942d416420d1b6148cd77e8a93ece8ba40c9aad8d4ac1a9`, 2,959,200 bytes.
Clean-tree, embedded-root and CLI smoke checks passed. Independent exact-build,
code and operator review approved with no substantive finding; the actual review
is bound in the handoff's version-2 `review-record.json`. Full checks and 12/12
no-override saved replay passed as recorded above. No additional native calls.

Preparation archive-copy check passed. Read-only preflight at 22:49:06 UTC
verified all 12 sources, tool, readiness, clean build and unused attempt label,
but storage failed: 415,860,875,264 bytes free versus 433,519,291,434 required,
a 17,658,416,170-byte (17.66 GB) shortfall. Threshold unchanged; nothing deleted.
One archive-preflight invocation initially used the wrong working directory and
failed before writing; rerunning from the documented original root passed.

Operator handoff: original checkout's
`target/calibration-fine-grid-guard10fs-r2-40-handoff/README.md`.
No attempt-40 authorization file, attempt directory, full-run launch or held-out
generation. Mac monitor installer is prepared but not installed for an unlaunched
run. Next: resolve the storage shortfall, repeat preflight, obtain separate full-run
launch approval, then fresh provenance/authorized archive checks, detached launch
and immediate Mac-monitor installation. Do not edit the reviewed build snapshot.


## September 26, 2026 UTC: storage cleanup completed; preflight passes

User authorized freeing space. Removed only raw simulator outputs from superseded
BLOCKED attempts 38 and 39 and matching scratch copies: 9,408 files including
duplicates, 29,304,078,727 unique raw bytes. Before any removal, verified hashes
against original archive seals and wrote each archive's `raw-removal-manifest.json`
with every path, size, SHA-256 and scratch-copy identity. Original seals were not
changed or resealed; every retained archive entry was rechecked afterward.
Net free-space gain: 29,287,895,040 bytes. No caches or application data removed.
Attempts 32/37, the successful 10 fs pilot, attempt-39 diagnosis and reviewed runner
remain unchanged. Reports, decks, streams, case/invocation records and hashes remain.
Cleanup record: original checkout `target/storage-cleanup-20260926/result.json`.

Fresh preparation preflight `preflight-20260926T225710Z.json` passed all input, tool, clean-build,
unused-label and storage checks: 445,156,020,224 bytes free versus 433,519,291,434 required
(11.64 GB margin). Prior failed preflight remains retained.
No full run launched. Next: separate full-run launch approval, fresh provenance and
authorized archive-copy checks, detached launch and immediate Mac-alert setup.


## September 26, 2026 UTC: approved attempt 40 running with Mac alerts

User explicitly approved launch (“i approve”) after storage cleanup passed.
Recorded exact authorization and review/build/profile identities; fresh preflight
passed with about 445.1 GB free. Fresh upstream issue/replies had unchanged
relevant content, and authorized archive-copy preflight passed.

Launched `calibration-20260926-r2-40` at 22:58:53 UTC using the reviewed clean
10 fs build. Runner PID 36122; detached wrapper PID 36082, reparented to launchd
(PPID 1) in its own process group. First native calls dispatched, no initial
stderr or terminal result. Run scope remains 4,116 conditions / 37,044 calls,
two workers; estimate 82 awake hours, unchanged numerical and resource limits.
Never edit the measured build or send SIGSTOP.

Installed `local.droop.calibration-r2-40-watch`, one-minute LaunchAgent. Initial
check exited successfully with state `watching`; acknowledged terminal alerts
are deduplicated. No test popup sent. State/config live under the user's
`Library/Application Support/Droop Run Monitor/calibration-20260926-r2-40/`.
Monitor checks resume after wake/login and do not detect a hung but live process.
Caffeinate runs only while this runner exists; keep plugged in, lid sleep pauses
progress. Launch verification and all operator records are in
`target/calibration-fine-grid-guard10fs-r2-40-handoff/calibration-20260926-r2-40/`
under the original checkout.

Next: observe terminal summary and actual case records, then archive and seal
once. Do not restart a failed run automatically. Held-out acceptance remains
unapproved and has not started.


## September 27, 2026 UTC: attempt 40 BLOCKED; real failure alert delivered

User reported the failure alert. Read-only diagnosis confirmed BLOCKED at
01:06:18 UTC after 7,644.855 awake seconds (2 h 7 min 25 s), despite CLI exit zero.
2,470 invocations returned, one originating failure and one cancelled sibling,
34,572 not run. Conditions: 274 validated, two invalid, 3,840 not run; no library.

Origin: NAND event 5 / slew 4 / load 1 / level 2, native call-2468. ngspice exited 1
in 1.845331083 s: “Timestep too small” at 9.16389 ns, step 7.8125e-26 s,
`v_in_b#branch`; partial trace 147,403 rows. Observed ITL4=1000, CHGTOL=5e-22, Gear.
The failure coincides with the falling-A source ramp start; the named branch is B.
Internal root cause remains unproven. Not a timeout or external interruption.
Sibling 5/4/2 level 2 was cancelled with SIGTERM; no forced kill or timeout.

Earlier failure points 5/1/3 and 5/3/2 validated. New point 5/4/1 was outside the
12-point pilot. Thus 10 fs spacing is insufficient for full-grid convergence.
The Mac monitor delivered the real failure at 01:07:40 UTC; user acknowledged
at 01:07:49, `finished: true`. Runner, wrapper and sleep helper have exited.

Archived full raw/deck/process/case evidence in the original checkout's
`docs/benchmarks/results/2026-09-26-cell-current-native-calibration-r2-40/`
(date follows launch label). Seal completed: 16,547 identities, 2,470 returned
proofs and 11,532 summary artifacts verified. Detailed result: `result.md`.
No simulator probes, settings changes, restart or held-out generation performed.
Next recommendation: bounded reproduction/corner diagnosis of 5/4/1 level 2,
then a broader nearby NAND screen before committing to another full run.


## September 27, 2026 UTC: attempt-40 diagnosis and wider 20 fs screen passed

User said “ok proceed” after the recommendation for bounded diagnosis and a wider
nearby screen. No production code/profile or measured-build edits; no official
restart or held-out references.

Twelve frozen isolated-deck calls completed in 25.230 awake seconds with no resource
failures. Exact 5/4/1 level-2 failure reproduced twice; both 147,403-row arrays match
the official partial trace exactly. Canonical 5/20/40/100/1000 fs guards, half/quarter
maximum timestep, first-order Gear and removal of helper knots each complete the
isolated deck; the cancelled neighbor completes unchanged. Spacing sensitivity is
not monotonic, and the internal solver cause remains uninstrumented. Completion
alone was not treated as production validation. Five fake bound tests passed.
Sealed 884-file diagnosis: original checkout
`docs/benchmarks/results/2026-09-27-cell-current-attempt40-diagnosis/`.

Selected uniform 20 fs for a fixed 48-condition / 432-call screen: all 40 new grid
coordinates of NAND event 5 plus eight difficult other-event points. Existing
canonical exporter and saved production checks used the explicit test-only guard
override; all other settings/limits stayed fixed. Independent operator review
approved, all 6,074 frozen inputs verified. Two workers, one awake-hour ceiling,
120-second child cap, 16 MiB raw and 1 MiB per stream; no retries. Numerical/process
failures would be collected across the selection, resource failures stop it.

Detached screen ran 01:18:59–01:34:31 UTC: **48/48 validated, 432/432 native calls
completed**, 931.464 awake seconds; no stop/error/resource failure. All three prior
failure points validated. Raw outputs total 2,985,100,056 bytes. Of 96 event
refinement comparisons, 90 used raw-full-window checks and six used the existing
one-sided discontinuity/feature-alignment checks. Do not describe all comparisons
as direct raw passes: original differences reached 29.730481 µA at 5/0/1; aligned
smooth differences there were 0.039450 µA. At 55/1/5, original 1.022790 µA became
0.762471 µA in the existing smooth-region comparison. No comparison limit changed.
This selection excludes nine shared legacy event-5 coordinates and most other
full-inventory conditions; full-grid convergence and model accuracy remain unknown.

Frozen inputs/output hashes and full-window endpoints verified. Sealed 9,252-file
screen archive: original checkout
`docs/benchmarks/results/2026-09-27-cell-current-guard20fs-screen/`.
Operator directory: `target/fine-grid-guard20fs-screen-20260927/`.
A typo in the verification script's review path interrupted the archival step after
copying; fixed the path and completed the first seal. Simulation evidence unchanged.

Mac screen monitor `local.droop.guard20fs-screen-watch` delivered actual pilot-pass
alert at 01:36:01 UTC, awaiting acknowledgement at handoff. Startup initially caught
Python before its executable path settled; verified unchanged PID/birth/arguments,
updated recorded identity before second absent observation, and restored zero
absent checks. No false popup sent. Exact private correction is hash-identified in
archive; no local absolute paths copied into the portable monitor record. Future
Python pilot launchers must wait for execution-started.json before capturing process
identity. Existing terminal alert acknowledgement remains deduplicated.

Next recommendation: package uniform 20 fs as the next exact production candidate,
with canonical-deck equality, saved replay, required clean build/review and fresh
preflights before separately approving a new full run. The evidence supports a
stronger candidate, not a guarantee of full-grid completion. Official attempt40
remains BLOCKED and sealed; do not resume its label.


## September 27, 2026 UTC: exact 20 fs production candidate implemented

User approved preparing the 20 fs candidate with “ok proceed.” Added fixture
`reference-profile-r2-calibration-fine-grid-guard20fs-provisional.json`, SHA-256
`c880dfea57d11dc56636e187ca13cdf0de56db0313b5a3b2f9a7471e43109237`.
Only guard spacing changes from 1e-14 to 2e-14; exact-hash parser/runtime bindings
inherit all prior settings, comparison rules and resource limits. Older profiles
keep their previous spacing. No default native simulator invocation added.

New regression first rejected the unregistered profile as expected. Focused tests
passed for both 10 fs and 20 fs: all 37,044 decks for each match their test-only
renderer and preserve other deck settings; stale review and modified bytes reject.
All 48 retained screen conditions then passed under the production 20 fs profile
with no diagnostic overrides. Results equal the original screen after removing
only override metadata; no new native simulations. Full checks are running with
logs in `target/check-logs/full-or892v_z`; record final result at handoff.

Prepared new operator directory in original checkout:
`target/calibration-fine-grid-guard20fs-r2-41-handoff/`.
Archive primitives and six inherited check records are explicitly unchanged;
current archive failure-retention test passed. New build/review/authorization
records were not copied. Next: clean fresh build, finish full checks, independent
exact-build review/version-2 record, input/storage/archive preflights, then separately
approved launch. No new full calibration or held-out test has started.


## September 27, 2026 UTC: 20 fs clean build reviewed; storage blocks launch

Exact candidate committed as `8c951fc8656d1721e2a00eb37690958e15e71e8e`.
Full `tools/check` passed: 1,080 Rust tests, eight ignored; 30 Python passed,
three skipped; formatting/whitespace clean. Logs: `target/check-logs/full-or892v_z`.
No new native calls; all 48 retained screen cases passed production replay with
no overrides and identical comparison results after removing override metadata.

Fresh clean build: `.worktrees/native-calibration-fine-grid-guard20fs-build` under
original checkout, own fresh release target. Runner SHA-256
`388ce89c8e0abdead9651b01d779e924dd546013ea1b3e78aa0ca8f330105e15`, 2,959,648 bytes.
Embedded-root, clean HEAD/status and CLI rejection smoke checks passed. Independent
exact-build/code/operator review approved without substantive findings; actual review
packaged in version-2 record. No new production or evidence edit after snapshot.

Handoff: original checkout
`target/calibration-fine-grid-guard20fs-r2-41-handoff/README.md`.
Archive-copy preparation passed. Fresh preflight at 01:58:06 UTC verified all
12 sources, native tool, readiness, clean build and unused label, but failed storage:
421,024,571,392 bytes free versus 433,519,291,434 required, 12,494,720,042 bytes short
(12.49 GB). No cleanup performed and threshold unchanged. Prior evidence, including
attempt40 and both new diagnostic/screen archives, remains retained.

No attempt41 authorization file or attempt directory; no full run or held-out
launch. Mac monitor installer ready for eventual launch. Next: resolve storage,
repeat preflight, obtain separate full-run approval, then fresh provenance and
authorized archive-copy checks, detached launch and immediate Mac-alert setup.
Do not modify the reviewed build, reuse a consumed label or auto-restart attempt40.


## September 27, 2026 UTC: approved attempt 41 launched with Mac alerts

User said “ok proceed” after the prepared candidate report identified storage and
launch approval as remaining requirements. Recorded that approval for the exact
reviewed 20 fs run in the handoff authorization; no held-out acceptance authorized.

Under the existing retention policy, removed only superseded attempt40 successful-
condition trace.raw files and identical scratch copies: 2,466 unique files / 4,932
including copies, 15,430,054,136 unique bytes. Hash manifest written before unlink;
original seal and all retained archive hashes verified unchanged. All five available
raw traces from failed/cancelled conditions retained, along with attempts32/37 and
all diagnosis/pilot/screen archives. First cleanup assertion incorrectly expected
six raw files (the cancelled call had none); stopped before deletion, corrected to
five and reran. Record: original checkout target/storage-cleanup-20260927/result.json.
Net free-space gain 15,435,694,080 bytes; fresh preflight passed at 436.2 GB free
versus unchanged 433.5 GB threshold. Build/inputs/tool/review unchanged; fresh
upstream provenance content and authorized archive-copy preflight passed.

Detached calibration-20260927-r2-41 started 11:41:25 UTC (07:41 EDT).
Wrapper PID93665 is reparented to launchd; Rust runner93687, caffeinate93688.
Exact commit8c951fc8656d1721e2a00eb37690958e15e71e8e and runner/profile hashes from
previous checkpoint. Two workers, 4,116 calibration conditions / 37,044 calls;
82 awake hours and 283 GB planning estimates, all fixed bounds unchanged.
Startup confirmed native dispatch, empty stderr and no completion record.

Mac job local.droop.calibration-r2-41-watch installed and loaded; first check
watching with absent_checks=0 and successful exit. Watches exact runner identity
every minute, verifies terminal summary/cases, alerts on completion or stop;
acknowledgement suppresses repetition. No test popup. Laptop on AC power.
Sleep pauses progress; local alerts wait until awake/logged in. Do not SIGSTOP,
edit measured tree, or auto-restart. Held-out references remain ungenerated.

Next: inspect progress and actual terminal case records; on completion archive
and seal once with the existing handoff scripts. Dispatch is not validation.


## October 1, 2026: attempt 41 BLOCKED; evidence sealed and offline diagnosis complete

All 37,044 native calls returned. Terminal result: 4,042 validated / 74 invalid
conditions, no library, outcome BLOCKED at refinement. Completed 11:35:09 UTC;
305,462.084 monotonic seconds (84.85 awake hours), 95.90 calendar hours. CLI exit 0
is not a pass. Mac failure alert acknowledged; runner/caffeinate exited. No restart.

Full raw evidence retained: 301,277,596,712 bytes. Original-checkout archive
`docs/benchmarks/results/2026-09-27-cell-current-native-calibration-r2-41/` sealed
once with 189,409 identities; 37,044 returned proofs and 115,248 summary artifacts
verified. No raw deletion. Successful attempt 37 and baseline 32 remain protected.

Sealed 15-file offline diagnosis:
`docs/benchmarks/results/2026-10-01-cell-current-attempt41-diagnosis/result.md`.
Operator folder `target/fine-grid-attempt41-diagnosis-20261001/`.
Primary failures: 50 corner-band prerequisites, 21 smooth-current cases, 3 jump-limit
cases (78 individual failure entries across level pairs). All 74 failures replayed
exactly using the original profile, no overrides or native calls. Held-out data
remains ungenerated.

All three signatures of all 50 corner cases refuse clusters extending 0.841–0.934 fs
past a source corner against 0.5 fs permitted on that side. 40/50 nevertheless meet
the 1 µA full raw-current maximum at both refinement pairs; this is not a full pass.
Remaining 10 also have raw mismatch. Jump discrepancies 1.060–1.944 µA are consistent
with near-side stencil contamination by finite transition samples. Smooth failures
range 1.000452–6.326480 µA; a universal numerical remedy is not established.

Development-only test instrumentation now records corner/jump details and offers
POWERSCOPE_REPLAY_DETAILED_DIAGNOSTIC=1 for all-level signatures/raw pair metrics.
Final replay preserved every state, reason and smooth peak. 42 discontinuity and 40
metric tests passed (focused-lw7ekfs_,focused-qg76rfkg), formatting/whitespace pass.
Production build/profile/limits unchanged. Full suite and independent code review
not repeated for test-only diagnostic instrumentation. Retained patch and source
hashes are in the diagnosis archive. Initial per-level diagnostic called raw
measurement rather than signature reconstruction; corrected inspection is in
signature-replay.jsonl, with initial output retained. Initial status reader was
too broad and printed a large summary; subsequent readers use selected fields.

Next: propose an offline raw-preserving treatment for finite source-corner
transitions and a principled jump estimator, preserve numerical budgets and test
all 74 failures plus retained passing/ringing evidence. Official comparison-rule
changes need an explicit amendment/review; current evidence does not authorize
relaxing checks or claiming recovery. Use a bounded native pilot only if the
remaining waveform discrepancies require new traces; do not repeat the full run
unchanged. Full official launch and held-out acceptance retain separate gates.


## October 1, 2026: Opus collaboration and corner prototype

Collaborated through the Claude CLI with verified model `claude-opus-5-5` and
explicit `--effort high`. Independent analysis and two follow-ups support a small,
raw-preserving corner-overrun rule. This is advice on a test-only candidate, not
an official measurement review or approval. Official attempt 41 remains BLOCKED.

Prototype in `src/cell_current/discontinuity/finite_corner_prototype.rs`, enabled
only in tests by `POWERSCOPE_REPLAY_FINITE_CORNER_PROTOTYPE=1`. A <=1 fs cluster
that overlaps exactly one prescribed corner band but cannot fit inside it keeps
all raw samples and that exact corner anchor. Multiple-corner ambiguity still
fails. No numerical limit, production profile, native runner or held-out input
changed. Five synthetic tests cover retention, shape/ambiguity rejection and
unchanged existing representations. The rule is developed on calibration data.

Saved-trace replay of all 74 failures: 50 now validate, 24 remain invalid with
exactly the original failure lists and smooth-error peaks (21 smooth, 3 jump).
All 84 deterministic passing samples (one per event) remain identical, excluding
the prototype label. This is not a full-grid regression. Source and binary hashes
were frozen before replay and verified afterward. No native simulations launched.
Operator evidence, source snapshot, Opus responses and pilot proposal are in the
original checkout's `target/attempt41-fix-collaboration-20261001/`.

Checks: 47 focused discontinuity tests; `tools/check full` passed 1,085 Rust and
33 Python tests, with 8 ignored tests and compiler warnings retained. Logs:
`target/check-logs/focused-8g0dqum4/` and `target/check-logs/full-99e4v6ly/`.
Formatting and whitespace pass. All original archives remain untouched.

Next proposed decision: seven-condition, 63-call calibration-only native pilot,
changing only RELTOL from 1e-5 to 1e-6. Keep CHGTOL 5e-22, existing VNTOL ladder,
maximum timesteps, 20 fs guard, ITL4=1000 and original limits. Estimated 15–40
minutes is unmeasured; proposed hard bounds 2 awake hours, 4 GiB, two workers,
120 seconds per child, no retries. Requires user budget/scope approval and a
prepared, identified, reviewed pilot before dispatch. No improvement would mean
further diagnosis, not a proven noise floor or permission to loosen limits.
Before official corner-rule promotion, add activation diagnostics and a shifted-
corner pair test, complete retained-baseline regression and bind/review the
explicit contract amendment. Attempt 31 raw ringing traces are unavailable;
32 and 37 are retained. Held-out approval remains a separate gate.


## October 1, 2026: approved RELTOL pilot finished — 6/7, not a pass

User approved the seven-case/63-call pilot, two awake hours and 4 GiB. Added a
fixed test-only RELTOL=1e-6 override, exact seven-case exporter and 63-deck test;
production profiles/runner behavior unchanged. Reused the frozen corner prototype.
All decks differed from attempt 41 only in RELTOL. `tools/check full` passed:
1,086 Rust and 33 Python tests, 9 ignored, warnings retained; log
`target/check-logs/full-9544gcui/`. Five process-bound and twelve monitor tests
passed. Opus 5.5/high independently approved the exact bounded diagnostic.

Detached pilot ran 18:11:43–18:18:41 UTC, 416.495 awake seconds. All 63 calls
returned, 61 with exit zero; 6/7 conditions validated. Four selected prior
waveform/jump failures recovered and both baseline passes stayed passing.
12/1/0 instead aborted event levels 0 and 2: timestep too small near 9.78472 ns,
node `v_in_s#branch`. S is DC0; A0 begins its transition at 9.784722222 ns.
That locates the failure but does not establish its cause. No retry or tuning.

Full raw outputs, including aborted traces (505,521,707 bytes), retained in the
original checkout's sealed 1,296-file archive:
`docs/benchmarks/results/2026-10-01-cell-current-relative-tolerance-pilot/`.
`result.md` and `analysis.json` report gated error metrics and limitations.
All 63 deck/stream/raw identities match the sealed archive. Operator folder:
`target/relative-tolerance-pilot-20261001/`. Runner and caffeinate exited. The Mac
failure alert was acknowledged; its monitor is finished and will not repeat it.

Next: diagnose the native convergence failure at 12/1/0 before another bounded
experiment. RELTOL=1e-6 alone is not ready for a broader/full run. Nineteen other
non-corner failures remain untested with the new setting. Official attempt 41
remains BLOCKED; no candidate library or held-out references were generated.
Any new native experiment still needs its own scope/resource authorization.


## October 1, 2026: mux corner diagnosis — 40 fs guard candidate

User's “ok go” authorized the follow-up diagnosis. Offline inspection found the
RELTOL-pilot aborts at 12/1/0 end one floating-point time increment past the A0
ramp corner. Error location `v_in_s#branch` is a held-DC source, not a switching
select input. Retained ngspice source does not uniquely distinguish iteration
exhaustion from step-history/truncation failure using this message alone.

Announced and ran eight bounded event-only calls (levels 0/2, one factor per
variant): ITL4 2000 failed both; ITL4 10000 completed level 2 only; 30 fs guard
completed level 2 only; 40 fs guard completed both through 18 ns. Iteration-only
aborts reproduced original partial arrays exactly. All retained RELTOL 1e-6;
guard variants retained ITL4 1000. Completion is not condition validation: no
controls or three-level accuracy replay in this screen.

Detached diagnostic took 27.245 awake seconds, two workers, below announced
10-minute / 1 GB caps. Five fake-process checks passed, input hashes verified
before/after, observed successful options checked. Native outputs including all
four aborted traces retained. Runner/caffeinate exited. No Rust/profile edits,
no official or held-out run. Original checkout's sealed archive:
`docs/benchmarks/results/2026-10-01-cell-current-relative-tolerance-failure-diagnosis/`.
Operator files: `target/relative-tolerance-failure-diagnosis-20261001/`.

Next proposed decision: repeat the seven-case/63-call pilot with RELTOL 1e-6,
guard 40 fs, ITL4 1000, same corner prototype and unchanged numerical checks;
previous budget 2 awake hours / 4 GiB, two workers, 120 s per call, no retries.
Not launched; needs user approval for the new experiment. The 19 untested
non-corner failures and official/held-out gates remain. Attempt 41 stays BLOCKED.


## October 1, 2026: approved guard40fs pilot passed — 7/7

User approved repeating the seven-condition/63-call pilot with guard40fs,
RELTOL 1e-6, ITL4 1000, same corner prototype and unchanged numerical limits;
2 awake hours / 4 GiB, two workers, 120 s/call, no retries. Reused exact checked
Rust source/verifier; no source/profile edits. Seventeen fake operator tests
passed. Opus 5.5/high independently approved the bounded diagnostic.

All 63 native simulations completed through 18 ns; all seven conditions
validated. The mux 12/1/0 event levels that previously aborted now finish and
its complete condition passes (max checked smooth discrepancy 0.616582 µA).
The other six remain passing. Full event/control checks and both refinement
pairs retained, no relaxed limits. Runtime 417.493 awake seconds; raw outputs
513,472,827 bytes, all retained. All 850 frozen inputs and 63 observed option
reports verified. Runner/caffeinate exited.

Launcher hit the known nohup/exec identity race after dispatch, before monitor
installation. Verified the original stable runner and completed only external
monitor setup; no duplicate launch/retry. Persistent Mac alerts active, with
acknowledgment suppression. Incident retained in monitor-setup.json.

Original checkout's sealed 1,332-file archive (1,489,520,646 logical bytes):
`docs/benchmarks/results/2026-10-01-cell-current-relative-tolerance-guard40fs-pilot/`.
Operator folder: `target/relative-tolerance-guard40fs-pilot-20261001/`.
See result.md, analysis.json and summary.json for all cases/metrics/limitations.

Next: propose a broader calibration-only screen covering the 19 other remaining
non-corner failures, then retained regression coverage before official promotion.
No broader/full run authorized or launched here. Official attempt 41 stays
BLOCKED. Corner-rule amendment, regression, clean exact build/review and official
run approval remain; held-out references remain ungenerated.


## October 1, 2026: remaining 19-case screen — 16/19, not a pass

User authorized the remaining 19 known non-corner failures. Added a narrow
ignored exporter with the exact list and a synthetic 171-deck/reset test;
production profiles and limits unchanged. Older 7/12 routes preserved.
Canonical comparison verified only RELTOL and source-knot changes from attempt
41; source voltages agree to 4.44e-16 V. New verifier reproduced every field of
the previous seven-case pilot. Full checks passed: 1,087 Rust, 33 Python,
10 ignored, warnings retained. Logs: `target/check-logs/full-0x_ianfj/` and
`target/check-logs/focused-t8ut2gsl/`. Seventeen fake operator tests and four
launcher identity tests passed. Opus 5.5/high independently reviewed the screen.

Scope: 171 calls, two awake hours / 4 GiB, two workers, 120 s/call, no retries.
Reused RELTOL 1e-6, guard 40 fs, ITL4 1000 and existing corner prototype. Pinned
sources shared through verified internal relative links. Fixed launch identity
race: reject nohup and require two identical readings one second apart; explicitly
check the full-suite PASS record. Launch and Mac-monitor attachment succeeded.

All 171 calls attempted: 164 complete 18 ns traces, seven native aborts.
Sixteen of nineteen conditions validate. Failures:

- 27/2/5: event levels 0/1 smooth difference 1.005839818 µA exceeds 1 µA;
  previously levels 1/2 failed at 1.007582435 µA. Changed pair, still invalid.
- 34/1/3: event levels 1/2 abort exactly at A-input corner 9.784722222 ns.
- 47/3/0: event level 0, initial-control level 0, final-control levels 0/1/2
  abort during preparation, roughly 12 ps after nearest source knots. Do not
  assume the same corner cause.

Runtime 1,962.817 awake seconds (32.714 minutes); no timeout/resource failure.
All 1,263,372,636 raw bytes retained, including partial traces. All 236 frozen
files and 171 source links verified; 164 successful option reports match.
All 15 repeated-deck groups have identical successful numerical arrays. Runner
and caffeinate exited. Mac failure alert awaiting acknowledgment at handoff.

Original checkout's sealed archive: 1,439 files, 171 links, 1,287,301,435 bytes:
`docs/benchmarks/results/2026-10-01-cell-current-remaining-failures-guard40fs-pilot/`.
Operator folder: `target/remaining-failures-guard40fs-pilot-20261001/`.
See result.md, summary.json, analysis.json and aborted-trace-corners.json.

Next: offline diagnosis of these three failures before another native proposal.
No full run launched. Attempt 41 stays BLOCKED. Do not combine the 50 old-setting
corner recoveries with this new-setting screen into a full-grid claim. Remaining
regressions, corner-rule amendment, clean build/review/official approval and
separate held-out contract gates remain. Held-out references ungenerated.


## October 2, 2026: recovery calibration attempt 42 is running

User authorized continued diagnosis, storage cleanup and launch through the next
active full calibration; no Claude consultation. Implemented the exact charge4
profile and reviewed finite-corner raw-retention rule at commit
`46984956d0b3fcfb33e6d03ccbbe4572c5c035b5`. Settings: CHGTOL 4e-22 C,
RELTOL 1e-6, ITL4 1,000,000, auxiliary source knots 40 fs. Existing accuracy and
resource limits remain. Rejected 2.5e-22 and 3e-22 native failures are retained;
the first 4e-22 screen stopped from a diagnosed temporary-file monitoring race,
fixed and tested before the fresh successful screen.

All 159 selected calibration conditions passed, including all 74 attempt-41
failures, all 84 event centers and regression 75/0/2: 1,431/1,431 native calls.
Production replay without test overrides reproduced all 159 results exactly and
all five difficult pilot cases. Legacy replay preserved all 756 states each for
attempts 37 and 32. Full checks passed: 1,093 Rust tests, 11 ignored; 30 Python
passed, three skipped; formatting and whitespace passed. Focused checks compared
4,590 decks. Independent exact-build review approved the fresh clean build and
was packaged with `tools/review-record` version 2.

Started `calibration-20261002-r2-42` at 07:56:48 UTC in the immutable
`.worktrees/native-calibration-fine-grid-recovery-charge4-build` checkout.
Scope: 4,116 conditions / at most 37,044 calls, two workers. At 07:59:52 UTC,
42 invocation evidence records were complete and 44 calls dispatched; runner
26812 was active. Terminal case validation is published after collection, so no
full-grid pass is claimed. Runner SHA-256 starts `8fd53494bb676538`; profile
SHA-256 starts `f66ffb6d3a154a6c`. Full identities, standing authorization,
preflights and launch verification are in the original checkout's
`target/calibration-fine-grid-recovery-charge4-r2-42-handoff/`.

Launch is detached from the app. Persistent Mac monitor
`local.droop.calibration-r2-42-watch` is watching; caffeinate 26813 prevents idle
sleep while the runner exists. Keep AC connected and the lid open. The completed
pilot's superseded alert was retired honestly, without a fake acknowledgment.
Storage preflight passed with about 500 GB free against 495.6 GB required.
Superseded raw cleanup has removal manifests; baselines 32/37 and current pilot
raw remain intact, with lossless filesystem compression. Current screen and
replay are sealed under the original checkout's
`docs/benchmarks/results/2026-10-02-cell-current-charge4-recovery-screen/`.

Next: observe this original run, inspect terminal case records including null
references, archive and seal its actual outcome. Never restart the consumed label
or edit its measured checkout. Held-out references remain ungenerated and require
the separate frozen-contract review and explicit user approval.

### Simple Explanation

The recovery passed the broad pilot and exact production replay. The complete
calibration is now running with storage, sleep protection and Mac alerts checked.


## October 2, 2026: attempt 42 stopped — BLOCKED

Supersedes the active-run status above. At 08:33:36 UTC (04:33:36 EDT), after
36.8 minutes, ngspice exited 1 on event 1 / slew 1 / load 3 / event level 1,
native call 0532. Diagnostic: time step too small near 9.78472 ns at
`v_in_a#branch`. No timeout, interruption or code-identity failure was recorded;
storage remained ample. There were 525 returned invocations and one failed;
58 conditions validated, one invalid, 4,057 not run. No candidate library.

This point was outside the successful 159-condition pilot and had passed in
attempt 41, exposing a regression from the revised settings. The Mac alert was
correct and is acknowledged; runner and sleep helper have exited. No restart.
All raw and other evidence retained in the original checkout's sealed archive
`docs/benchmarks/results/2026-10-02-cell-current-native-calibration-r2-42/`:
6,820 identities, all 525 returned proofs and 5,694 summary artifacts verified;
failed-call deck/raw/streams additionally match its process-failure proof.
See `result.md` and `failure-analysis.json`. Documentation whitespace checked.

Next: focused reproduction and diagnosis of this new failed input corner before
another setting or full run. Attempt 42 is consumed; never reuse its label.
Held-out references remain ungenerated.

### Simple Explanation

The full run hit a new simulation failure outside the pilot and stopped. The
failure is preserved; the pilot did not guarantee complete-grid success.


## October 2, 2026: focused attempt-42 diagnosis — candidate found

Reproduced the exact failed 1/1/3 event-level-1 deck: its numerical array matches
attempt 42 byte for byte and stops at the input corner 9.784722222222222 ns.
ITL4 100,000 and 1,000,000 reach the same failed trajectory; the larger ceiling
only delays this abort. Eight isolated probes identified possible changes.

Checked three single-setting candidates on six complete conditions, including
the new failure and five earlier difficult conditions. CHGTOL 5e-22 passed 4/6
(native failure plus accuracy failure); 20 fs knot spacing passed 5/6 (native
failure); **80 fs spacing with CHGTOL 4e-22 passed 6/6, all 54 native calls**.
All existing comparison limits remain. Across 54 canonical decks, only source
knot lines change; voltage ramps agree within 2.22e-16 V. Event 27's limiting
comparison is 0.998134925 microamps against 1 microamp: only 0.1865% margin.
This is a diagnostic candidate, not a promoted profile or full-grid validation.

Corrected an inherited replay override/profile mismatch under a fresh diagnostic
label; retained its refusal and nine native traces. An unsupported exporter
option was also refused before dispatch and corrected. Five fake-process checks
passed for each operator setup; no production Rust source or frozen build changed.
All diagnostic processes and temporary sleep assertions exited. No full restart.

Original checkout's sealed evidence:
`docs/benchmarks/results/2026-10-02-cell-current-attempt42-focused-diagnosis/`
(1,783 hashed files, 224 source links, all 179 native invocations preserved).
Operator paths are `target/attempt42-corner-diagnosis-20261002/` and
`target/attempt42-focused-candidates-20261002{,b,c}/`. See archived `analysis.json`
and `guard80/candidate-verification.json`; documentation whitespace passed.

Next proposal: 255 calibration conditions / 2,295 calls, combining the previous
159-condition screen with all 7x7 points for affected event classes 1 and 5.
Estimated 2–3 awake hours; proposed hard cap four hours / 24 GiB / two workers.
The exact selection is retained in `guard80/next-screen-proposal.json`; it has not
been launched. Only after broader coverage passes should a new exact profile,
checked build and review support another full calibration. Held-out untouched.

### Simple Explanation

One small breakpoint change passed the targeted checks, while two alternatives
moved the failure elsewhere. Broader coverage is needed before another long run.


## October 2, 2026: approved 80 fs broader screen — running

The user approved the proposed 255-condition diagnostic and said to continue.
Launched detached at 16:59:27 UTC (12:59:27 EDT), with two native workers,
2,295 calls, a four-awake-hour cap and 24 GiB directory cap. Selection is the
previous 159 points plus every 7x7 point for event classes 1 and 5; exact compact
selection SHA-256 starts `f9dea6e8e63c227a`. Charge remains 4e-22 C, RELTOL 1e-6,
ITL4 1,000,000; only source-knot spacing becomes 80 fs. No comparison limit changed.
Full calibration remains stopped; held-out references remain ungenerated.

Added only a test-only exporter and synthetic selection regression test. Full
checks passed with two test threads: 1,094 Rust tests, 30 Python tests with three
skipped, formatting and whitespace. The first full check hit an existing 500 ms
process-cleanup timing assertion; it passed alone in 0.04 s and in the full rerun
without changing the limit. All logs retained. Also passed 26 fake operator tests,
matched all 54 prior candidate decks byte for byte, and reproduced all six saved
candidate results exactly without additional native calls.

Original checkout operator directory:
`target/recovery-guard80-regression255-20261002/`. Its verifier, source snapshot,
2,295 decks, protocol and checks are frozen by 4,690 file hashes. At 17:00:20 UTC,
18 simulations had completed, one condition was validated and none had failed;
the second condition was awaiting validation. Runner 78306 and its caffeinate
78307 were live. Persistent Mac alert job
`local.droop.recovery-guard80-regression255-20261002-watch` was watching. Temporary
preparation sleep helper was retired after the runner's assertion was verified.
About 490 GB free at launch versus 47.2 GB required. Mac reported battery power;
keep AC connected and the lid open. App restarts do not own this detached runner.

Next: inspect every invocation and terminal case, preserve and archive the actual
outcome. This diagnostic does not authorize or establish full-grid success. A
passing screen would support the exact profile/build work before another official
calibration; a failure must be diagnosed without retrying this consumed label.

### Simple Explanation

The broader check is now running with alerts and sleep protection. It tests whether
the promising fix also works across the two affected events and earlier trouble
spots before another long calibration.


## October 2, 2026: 80 fs screen failure diagnosis — no fix established

Diagnosed the first four reported failures and a fifth observed during analysis:
2/3/3 level 1; 5/1/1 level 1; 5/1/3 level 2; 5/2/2 level 1; 5/4/6 level 1.
All are NAND2 event simulations aborting at the start of the A-input ramp; each
condition's other eight calls completed. All report timestep-too-small at
`v_in_b#branch`, although B is constant near the failing A transition. Last
accepted times lie within 0.000169 fs of the ramp start. Reported failing steps
are below binary64 time spacing there. No timeout or resource failure recorded.
This locates the convergence failure, but does not identify ngspice's exact
internal failing equation; the named B branch alone is not a physical root cause.

Event 2/3/3 is a controlled regression: all checks passed at 40 fs; at 80 fs only
the V_IN_A deck line differs, with the same executable and model-source hashes.
All five conditions validated in attempt 41, but that run had several different
numerical settings and cannot isolate a remedy. Wider knot spacing is not a
robust repair; it trades failures between points. Do not promote this candidate.

Offline analysis verified 89 source-file hashes/records, the five failed raw
arrays and streams, all 40 companion calls, and five earlier validated cases.
Reproducible script and evidence: original checkout's
`target/guard80-failure-diagnosis-20261002/{analyze.py,analysis.json}`.
No new native calls, edits to active evidence, numerical relaxations, or restart.
The approved bounded screen continues collecting results; this is not its final
failure inventory. Next: preserve its terminal result, then isolate solver handling
of source-ramp corners before proposing a replacement numerical protocol.

### Simple Explanation

The 80 fs change fixes some cases but breaks others. The failures occur when the
simulator starts an input ramp, so another long run with this setting is unwarranted.


## October 2, 2026: NAND-only KLU candidate — targeted replay passes

Investigated ngspice47 source and tested the alternate matrix solver without
changing the live screen. KLU completed all five failed NAND decks at unchanged
80 fs spacing, waveforms and tolerances. A full-condition KLU diagnostic validated
10 conditions, but flip-flop47/3/0 level0 hit the120-second child cap; eight calls
were never launched. Uniform KLU is therefore not ready. The resulting pilot-failed
Mac alert is correct and belongs to the supplemental trial, not the original screen.

A fixed per-cell candidate (KLU for NAND2, SPARSE for every other cell) then replayed
99 retained native calls across11 complete conditions: **11/11 validated**. Six
NAND conditions use the new KLU traces; five other conditions use identical earlier
SPARSE80fs traces. Exact decks, sources, settings and observed solver banners were
checked; no conditional retry or limit change. This is calibration-only diagnostic
evidence, not an admitted production policy or full-grid result. The first bypass-off
probe was my error: bypass already defaults to zero. Its five failed arrays match
the originals exactly; KLU+bypass-off duplicates KLU, not a second fix.

Only test-only KLU deck/replay support changed in this worktree. Tests cover exact
nine-deck changes, reset/thread isolation and rejecting missing/wrong solver evidence.
Full checks passed:1,096 Rust,30 Python plus3 skipped, formatting and whitespace;
26 fake operator tests also passed. Full log: `target/check-logs/full-2xrekrob/`.
Saved same-level overlap checks locate large raw differences in preparation before
the2..18ns analysis window; within that window five compared pairs differ by at
most4.462pA. No claim beyond this small comparison set.

Sealed original-checkout archives:
`docs/benchmarks/results/2026-10-02-cell-current-klu-fix-diagnosis/`
(1,681 hashes;106 new native launches and114 invocation records, including failures
and eight not-launched records) and `2026-10-02-cell-current-klu-followup-checks/`.
Operators: `target/guard80-solver-fix-probes-20261002/`,
`target/guard80-klu-complete11-20261002/`, and
`target/guard80-nand-klu-replay11-20261002/`. All raw preserved; no full restart.

At19:10UTC the original255-condition screen remained active:1,628/2,295 calls,
175 validated conditions, the same five NAND failures. Runner78306, caffeinate78307
and its persistent monitor remain active; Mac now on AC. Next: finish that screen,
preserve its terminal result, and check for any non-NAND failures. Proposed broader
candidate check needs56 NAND conditions/504 new calls, about25 serial native minutes
plus overhead, replaying199 unchanged conditions. It is not launched; exact selection
is in `target/nand-klu-next-screen-proposal-20261002.json`. A new production profile,
contract/build review and official admission remain required before a full run.
Held-out references remain ungenerated.

### Simple Explanation

The alternate solver fixes the tested NAND failures, but is too slow for one flip-flop
case. A fixed NAND-only choice passed the targeted checks while the original screen
continued. Broader coverage is still needed before another long calibration.

## October 2, 2026: approved 56-condition NAND check running

User approved the proposed 56 NAND conditions / 504 native calls. Launched
`target/guard80-nand-klu-screen56-20261002/` in the original checkout at
20:00:28 UTC (16:00 EDT), detached runner76011 and caffeinate76012. One worker,
nice10, 60 awake-minute / 6 GiB caps; 120 seconds per native call, no retries.
Frozen protocol, selection, 504 exact decks, source snapshot and verifier hashes
are retained there. Each deck differs from the original screen only by `.option
klu`; stimuli and accuracy checks are unchanged. All26 fake operator tests pass;
the reused source/verifier match the prior full-check snapshot. A preparation-only
assertion initially used incorrect control-kind names; corrected before any native
launch, with the unused first preparation retained. No production code changed.

First condition2/3/3 validated with KLU; further calls progressing. Persistent Mac
monitor `local.droop.guard80-nand-klu-screen56-20261002-watch` is watching. Original
screen remains untouched and active:2,036/2,295 calls,221 validated conditions,
same five NAND failures at20:00UTC. Mac was on battery; user reminded to plug in
and leave the lid open. Next: inspect both terminal results and preserve evidence;
only after verifying all199 non-NAND conditions may their identical SPARSE traces
be combined with the new56-condition NAND replay. This diagnostic does not admit
another official full calibration. Held-out references remain ungenerated.

### Simple Explanation

The broader NAND fix check is now running with alerts and sleep protection. Its
first condition passed. Both completed screens must be checked before deciding
whether the fixed per-cell solver choice is ready for an official build.

## October 2, 2026: both screens finished — one separate blocker remains

Verified terminal results: original255 finished at20:39:31UTC,249 passed/six failed,
no early stop or operator error. All2,295 native calls returned;2,290 exited zero.
Failures are the five previously identified NAND conditions plus flip-flop71/2/6:
event levels0/1 smooth-current difference1.0137497805uA exceeds the unchanged1uA
limit (about1.375%). NAND-only KLU screen finished at20:27:18UTC in1,609.769 awake
seconds:56/56 passed,504/504 native calls succeeded, including all five prior NAND
failures. Both runners and sleep guards exited; both terminal alerts acknowledged.

Verified frozen hashes and retained both complete evidence sets, including all raw
traces and failures, in the original checkout's
`docs/benchmarks/results/2026-10-02-cell-current-guard80-screen255-and-nand56/`:
23,352 indexed files and2,799 native invocation records. APFS clones preserve the
producer files. Machine-specific operator files remain local with portable hashes.
No combined255 replay was performed because the non-NAND-pass prerequisite failed.
No full calibration restart or held-out generation. Next: diagnose flip-flop71/2/6
from saved traces without relaxing limits, then assess a bounded remedy. No source
change or repeated Rust suite was needed for this terminal verification/archive.

### Simple Explanation

The broader NAND check passed. The original screen found one separate flip-flop
accuracy failure; that remains the blocker before another official calibration.

## October 2, 2026: flip-flop71 targeted remedy passes; regression running

User requested fixing the remaining failure. Offline exact-deck replay reproduced
71/2/6's1.0137497805uA smooth-current error at4e-22C; raw inspection localizes it to
an internal switching feature near37.335ps relative to the event. The level1 feature
has a broader/deeper excursion than levels0/2. This identifies the numerical shape
mismatch, not a proven internal ngspice root cause. No comparison rule was changed.

Two bounded complete-condition diagnostics changed only charge tolerance, preserving
SPARSE,80fs knots, RELTOL1e-6, ITL4=1M and the1uA limit. All18 native calls and both
nine-call condition checks passed. CHGTOL2e-22C: adjacent-level smooth errors
0.237091/0.195722uA;1e-22C:0.292508/0.299291uA. All controls and other checks passed.
Frozen snapshots use the previously checked verifier;26 fake operator tests passed
per prepared operator. No Rust/production source change or repeated full suite.
Sealed evidence in original checkout:
`docs/benchmarks/results/2026-10-02-cell-current-flipflop71-charge-fix/`
(308 hashes,18 native invocation records, all raw retained). Research/operator files:
`target/flipflop71-fix-research-20261002/`, `target/flipflop71-charge{2,1}-20261002/`.

Started `target/flipflop-charge2-regression67-20261002/` at20:53:57UTC, detached
runner29855/caffeinate29856, persistent monitor
`local.droop.flipflop-charge2-regression67-20261002-watch`. Tests all67 remaining EDF
flip-flop conditions from original255; prior71/2/6 supplies the other condition for
68-condition coverage.603 new calls, two nice10 workers,120s/child,120 awake-minute
and8GiB caps,20GiB free-space requirement, no retries. Exact603 decks verified to
change only uniform charge tolerance to2e-22C; all26 fake operator tests pass.
First condition36/3/3 validated;13/603 calls returned, no failures at20:55UTC.
Mac remained on battery71%; user reminded to connect power and leave lid open.

Candidate is a fixed cell-based diagnostic policy: NAND2 KLU/4e-22C; EDF flip-flop
SPARSE/2e-22C; other cells SPARSE/4e-22C. No outcome-dependent retries. Broader
regression remains pending; do not claim a combined255 pass or promote a profile
before its outcome. Next: collect/verify/archive terminal result; if successful,
replay the full255 fixed-policy set from exact retained calls, then implement and
review the hash-bound production profile before official admission. No full
calibration restart or held-out generation.

### Simple Explanation

Tighter numerical precision fixed the remaining case in two targeted tests, with
room below the unchanged error limit. A broader flip-flop check is now running to
see whether that setting introduces problems elsewhere.


## October 3, 2026: fixed cell policy passes the complete screen

Standing user authorization now covers autonomous recovery through a successful
full calibration, with existing limits unchanged; held-out acceptance is excluded.
EDF charge2 regression passed 67/67 conditions and 603/603 native calls. Combined
fixed-policy replay passed 255/255; production-profile replay also passed 255/255
with no test overrides and identical convergence measurements. This remains a
subset, not a full-grid result.

New exact profile `335f1a3a…` uses 80fs source knots, NAND KLU/charge4e-22,
EDF SPARSE/charge2e-22 and other cells SPARSE/charge4e-22. Cell selection is fixed;
no retries or changed comparison limits. Runtime checks require both solver
reports and correct cell-specific tolerances. Regression tests cover canonical
decks, profile identity, admission and wrong/missing/conflicting runtime settings.
`tools/check full` passed: 1,098 Rust tests (12 ignored), 30 Python (3 skipped),
formatting and whitespace. Logs: `target/check-logs/full-3qp7utbz`.

Evidence: original checkout's
`docs/benchmarks/results/2026-10-03-cell-current-fixed-policy-screen255`.
Next: finish storage preparation, fresh clean build, single independent exact-build
review and v2 binding, preflights, then detached attempt43 with persistent alerts.
The measured storage prerequisite is 499,082,559,456 bytes free. The first source
clone consolidation saved no meaningful space; those files already shared blocks.

### Simple Explanation

The fixes passed all 255 screening conditions with the actual production code.
The full calibration is still required; preparation and monitoring continue
under the user's standing authorization without another start prompt.


## October 3, 2026: official attempt43 active under standing authorization

Started at01:50:56UTC (October2,21:50EDT), detached operator31274, runner31293,
sleep guard31294. Exact clean build commit38d31527c7db72b6bd6742712d821af05016f4b7;
runner SHA2563fbc75c62bb752510aca1e3ed15303ed3012d49fef297eed6b6e3a3b283a6c82.
Independent review approved, artifact SHA2561e213dd416a252ded6594759085fc31e275d4828e0315508524b707d7e9b731a;
fresh v2 record, source/tool/readiness checks, archive clone probe, unchanged
upstream issue check and storage preflight passed. Free500.2GB versus499.1GB
required before dispatch. Handoff in original checkout:
`target/calibration-fine-grid-cell-policy-r2-43-handoff/`.
Build: `.worktrees/native-calibration-fine-grid-cell-policy-build` (do not edit).
Label: `calibration-20261003-r2-43`;4,116conditions/37,044calls, two workers.

Persistent Mac monitor `local.droop.calibration-r2-43-watch` and AC sleep assertions
confirmed. Standalone read-only `live-replay-watch.py` watches completed nine-call
conditions using the frozen production verifier, no overrides and no simulator
launches; one synthetic eligibility/identity test passed. Its results are early
diagnostics, not the official terminal decision. Operator PID37076; output
`live-replay/state.json`. Official cases are published at terminal completion,
so absence of case files during execution does not imply zero internal checks.
At01:57UTC134 native directories were reserved; no terminal failure.

Storage cleanup retained protected32/37 and every current raw byte. Retired only
manifested superseded42/charge4 raw, retaining difficult cases; recovered7.6GB.
Transparent compression preserved11,430current raw copies/hash identities and
recovered14.6GB. Regenerable caches/compiler intermediates supplied the remaining
reserve. An inactive VM image was stored sparsely with identical SHA256; no VM
session data or Docker containers/volumes were removed. Initial compression
metadata-copy and rsync destination-shape errors affected temporary copies only;
original-byte checks passed before replacements. All cleanup records are in
`target/flipflop71-fix-research-20261002/`.

Next: continuously monitor official completion and read-only convergence state;
diagnose any failure without changing limits or editing this build. Verify every
terminal case and all37,044invocations, archive/seal before claiming success.
The active autonomous recovery goal remains unfinished; no held-out generation.

### Simple Explanation

The full run is active with alerts, sleep protection and early accuracy checks.
The screened fixes passed; success still depends on the entire run passing.


## October 3, 2026: attempt43 blocked; bounded NAND diagnosis active

Attempt43 stopped at02:38:37UTC. Official summary is BLOCKED (CLI exits0 even
for BLOCKED):973 returned calls, one failed,36,070 not run;108 validated
conditions, one invalid,4,007 not run. Failure: NAND event2/slew1/load3, event
level0, native call0972. ngspice exit1 after32.131394333s: timestep too small at
9.78472ns, attempted step3.125e-25s, node `v_in_b#branch`. KLU/charge4e-22 were
observed. Not a timeout, signal, sleep or disk failure. Input ramp starts there;
internal root cause remains unproven. Both inverter grids49/49 and first10NAND
conditions passed; attempt42's old stopping point1/1/3 passed in this run.

Archived/sealed all retained evidence in original checkout:
`docs/benchmarks/results/2026-10-03-cell-current-native-calibration-r2-43`:
9,061 hashes;973 returned native proofs;7,038 summary artifacts. Failed raw/deck
also checked against the exact process-failure record. All current raw retained.
The detached early replay ended at108/108pass; it cannot validate a failed child.
Read-only inspector initially counted `.process-failure.json` as a normal proof;
that diagnostic count did not change official973-returned/one-failed reporting.

Standing authority covers continued recovery. Started detached bounded
`target/nand2-1-3-numerical-probe11-20261003`, runner82400/sleep guard82401:
11 single-event-level0 calls, two workers,120s/call,30awake-minute/2GiB caps,
no retries. Reuses checked frozen production verifier;26fake operator tests pass.
Canonical-deck exporter proves only charge, auxiliary knot spacing or solver
changes. Baseline failure reproduced; charge1e-22 also failed. Remaining probes
include other charges,160/320fs spacing and SPARSE. Exit success is only a
screen; all9 event/control/refinement calls must pass before choosing a fix.
Research: `target/attempt43-nand-recovery-20261003/` in original checkout.

Next: finish bounded diagnosis, inspect traces and complete nine-call checks for
promising fixed settings, then broaden NAND coverage before another official
build/run. Keep limits unchanged and preserve failed attempts. Held-out remains
excluded; active autonomous recovery goal is unfinished.

### Simple Explanation

The full run found a new NAND failure outside the earlier screening points.
The failure is preserved, and a small numerical-settings probe is running to
find a fix before spending time on another full calibration.

## October 3, 2026: complete NAND regression active

Attempt43's 11-call diagnostic reproduced failure for KLU/80fs at all seven
charge tolerances tested. KLU/160fs and320fs each passed the failed call and
separate complete nine-call condition checks under unchanged comparison limits.
Sealed29-call evidence: `2026-10-03-cell-current-nand-guard-recovery-pilot`
(391 hashes). This establishes only the targeted condition, not the full grid.

Detached `target/nand-guard160-screen392-20261003` started03:25:39UTC in the
original checkout: runner96845, sleep guard96846, persistent Mac alert job
`local.droop.nand-guard160-screen392-20261003-watch`. All392 NAND calibration
conditions/3,528calls, two workers,120s/call, six awake-hour and32GiB caps;
56GiB minimum free. First six conditions are all known NAND native failures;
all six passed, followed by2/0/0. Only diagnostic override is160fs auxiliary
source-knot spacing; production335f profile supplies KLU/charge4 settings.
Other cells are not simulated. No held-out references or relaxed limits.

Added a test-only canonical exporter and a test proving exact coverage against
the manifest. Expected missing-helper test failed first; focused saved_replay
checks then passed7tests (9ignored), logfocused-0pag2cwi.27fake operator/monitor
tests passed; whitespace clean. Frozen verifier SHA256
`1d39ca9ce5032225ab6134f88ef2db5b358ddf0e08efc3c511402e29ac0f6b49`.
Live evidence uses a frozen source snapshot; DEV may be edited separately.

Found stale inherited profile metadata in production255 and targeted9-call
identity files: they claimed the previousf66 hash while actual profile bytes and
frozen-file hashes correctly bind335f. New392 identities compute actual hashes.
Retained archives remain unchanged; clarification is recorded in
`target/attempt43-nand-recovery-20261003/metadata-clarification.json`.
Also fixed the new diagnostic monitor's expectation of a test-only corner flag:
production-profile replay has no such override. Added a regression for this.

Next: monitor all392 results; diagnose any failure. If all pass, implement a new
exact-hash NAND160fs profile retaining80fs for other cells, verify production
replay/full checks, fresh clean build, independent exact-build review/v2 record,
resource admission, then next detached official run under standing authorization.
Full successful calibration remains the active goal; no new approval needed.

### Simple Explanation

The candidate fix passed every previously known NAND failure. A broader check
is running before the next full calibration, with alerts and sleep protection.

## October 3, 2026:160fs rejected; complete320fs NAND screen active

The160fs screen found native timestep collapse at2/1/5 event level0 and2/3/6
level2. Retired it intentionally at03:42:17UTC after the replacement was live:
549 dispatched calls,546 successful, two numerical failures and one SIGTERM
cancellation;58validated conditions, two native-invalid, last group interrupted.
Runner96845/sleep guard96846 ended. Its monitor job was deliberately unloaded
with a retirement record, not a fabricated acknowledgement. Final summary marks
stopped=true. Sealed evidence `2026-10-03-cell-current-nand160-rejected-screen`:
7,693hashes and558calls including the next targeted nine-call check.

320fs passed all nine calls/comparisons at the newly failed2/1/5 condition.
Detached `target/nand-guard320-screen392-20261003` started03:40:11UTC:
runner13768, sleep guard13769, persistent Mac monitor with matching name.
Same392NAND conditions/3,528calls, two workers,120s/call, six awake-hours,32GiB
cap,56GiB free prerequisite. Frozen checked verifier1d39ca9c and production335f
profile; only320fs guard override.27fake operator tests passed. At03:44UTC:
174native calls,19validated conditions, no native or comparison failures;
actual processes and monitor confirmed live. Free483.7GB. Check both native
execution records and case results: failed native calls do not create replay
case files. An earlier live pass count overlooked this until the native-record
scan; no terminal success was claimed from that incomplete count.

DEV now contains a provisional exact-profile160fs implementation (not committed,
not cleared for official use). Profile6c48efdf changes only the fixed cell-policy
name, selecting NAND160fs and retaining80fs/other settings for other cells.
801deck comparisons, hash rejection, limits and review bindings pass; runtime
rejection tests cover old/new policies. Expected test failed before implementation.
Full tools/check passed in full-m0dpo3qx:1,100Rust tests,13ignored;30Python passed,
3skipped; formatting/whitespace passed (455existing compiler warning headlines).
This software result does not rescue the numerically failed160fs candidate.
Amendment `docs/development/calibration-nand-guard160.md` explicitly records
rejection. Revise/replace these uncommitted candidate changes only after a
complete numerical screen identifies a successful setting; preserve older
committed profiles. Live320fs evidence uses a separate frozen source snapshot.

Next: monitor complete320fs screen; diagnose any native or comparison failures.
If it passes, adapt the provisional source/fixture to320fs, production replay
without diagnostic overrides, full checks on final changes, then fresh clean
build/review/v2 admission/resource checks and next official run. Standing
calibration authorization applies; held-out acceptance remains excluded.

### Simple Explanation

The broader test exposed two more failures, so the first candidate was rejected.
The next candidate passed the targeted repair and is undergoing the full NAND
check. The successful full calibration is still the unfinished goal.

## October 3, 2026: charge-floor diagnosis; full NAND screen active

The 320fs and 1ps spacing candidates were rejected by broader native failures.
Stronger pivot selection failed all15 probes. Backward Euler passed9/10 complete
conditions; trapezoidal passed7/10, including one integrated-current failure.
Evidence sealed in `2026-10-03-cell-current-nand-spacing-recovery` and
`2026-10-03-cell-current-nand-integration-diagnosis` (511calls,7,446hashes for
the latter). No candidate above is cleared for an official run. The uncommitted
160fs production candidate remains rejected and must be replaced before admission.

An isolated instrumented ngspice47 build reproduced all8 retained native failures:
current iterations fluctuate beyond tolerance after timestep reduction near ramp
corners. Disabling transistor bypass fixed0/8. Source CKTterr multiplies CHGTOL
by RELTOL, giving a4e-28C floor for the current4e-22/1e-6 settings. Raising only
the internal charge floor to4e-20,4e-18 or4e-16 passed all15 targeted Gear probes.
This supports a roundoff/step-reduction diagnosis, not a proof of every cause.
Research binary013baa27 is diagnostic only; pinned official ngspice is unchanged.
Sealed31-call evidence: `2026-10-03-cell-current-nand-charge-floor-diagnosis`.

Complete known10 pilots then both passed90/90 native calls and10/10 conditions
at4e-20 and4e-18, with the original Gear2/KLU/80fs waveform policy and unchanged
current/voltage tolerances and comparison budgets. No held-out data. New monitor
regression checks charge override identity;29fake operator tests passed per pilot.
Frozen verifierdb38aaa7 includes the tested integration diagnostic override; it
is disabled for charge pilots. Source snapshots are separate from DEV.

Detached `target/nand-charge4e20-screen392-20261003` started14:30:45UTC:
runner47608, sleep guard47609, persistent Mac alert job with matching run name.
All392 NAND calibration conditions/3,528calls, two workers,120s/call, six awake
hours,32GiB directory cap,56GiB free prerequisite. Known10 pass is enforced by
the launcher. At the early read75calls and8conditions passed with no failures;
read current native execution records plus case results for live status.

Next: finish this complete screen and diagnose any failure;4e-18 is a separately
validated known10 alternative, not yet a full-screen pass. Once robust, replace
the rejected160fs candidate with an exact-profile cell policy, production replay,
full checks, clean build, one real independent exact-build review/v2 record,
resource/readiness admission, then detached official calibration under standing
authorization. Successful full calibration remains the active autonomous goal.

### Simple Explanation

The simulator was taking steps so small that numerical noise prevented it from
settling. The new candidate passed the known difficult cases without changing
the accuracy limits. The broader NAND check is running before another full run.

### Charge-floor implementation and checks (October3 handoff)

Replaced the uncommitted rejected160fs implementation with provisional NAND-only
CHGTOL4e-18 C, exact profile91c2266102b1068b836c69e113b0f248bb6eaf4a2bc19f6169b1ccd46b6ebb22.
Fixture `reference-profile-r2-calibration-fine-grid-nand-charge4e18-provisional.json`;
amendment `docs/development/calibration-nand-charge-floor.md`. Other cells, all
waveforms, methods, budgets and earlier profiles remain unchanged. Rejected160fs
source diff/fixture/document retained under the local recovery research folder;
its untracked provisional fixture/document were removed from DEV.

Test-first rejection: focused-bwaihn8_ failed on the new unbound profile as expected.
During replacement, three old test calls still used the removed cell-specific
guard signature; compilation caught this, and the calls were corrected. The new
837-deck/limits/hash/admission regression passed in focused-i25xnhi_.
Full tools/check passed in full-ibty5pfj:1,102Rust tests,13ignored;30Python tests
passed,3skipped; formatting and whitespace passed.455existing compiler warning
headlines. No substantive code changes after this full check. Independent
exact-build review remains pending; no new official build/run yet.

Both full NAND screens are active:4e20 runner47608/guard47609(start14:30:45UTC),
4e18 runner51732/guard51735(start14:36:03UTC). Both detached with persistent Mac
monitors confirmed watching and no monitor errors.4e18 is provisionally preferred
for greater distance from roundoff; neither is a completed full-screen pass yet.
Current live counts are recorded below; always inspect actual execution/case
records next. Both use frozen diagnostic verifierdb38aaa7, not the edited DEV.

Sealed known10 evidence: `2026-10-03-cell-current-nand-charge-floor-known10`:
180calls,1,655hashes. Losslessly compressed completed diagnostic evidence:1,445
unique raws,2,902copies,all hashes and archive seals unchanged; about5.6GB freed.
Manifest/result: `target/attempt43-nand-recovery-20261003/completed-nand-diagnostics-compression-*`.
No protected32/37 or active-run raw files were changed.

Next: finish both392-condition screens. Once a candidate passes, perform exact
production replay without diagnostic overrides using full NAND data plus the
199non-NAND conditions from fixed-cell-policy-replay255 (56old NAND conditions
are replaced). Expected combined scope591conditions/5,319calls; derive and verify
this from actual selections, not an assumed84x3 layout. Then archive, prepare
storage, fresh clean build, one actual independent exact-build review/v2 record,
readiness/resource checks and detached official calibration under standing
authorization. Estimated official reserve remains~499GB; completed superseded
raws can be retired with manifests when no longer live baselines. Preserve32,37,
week-one and current live replay baselines. Caches total only~2GB; leave unrelated
Docker/user files alone. Active autonomous goal remains unfinished.

Live read 2026-10-03T14:51:34.602687+00:00: [{"candidate": "4e20", "native": 696, "validated": 77, "native_failures": 0, "comparison_failures": 0}, {"candidate": "4e18", "native": 494, "validated": 54, "native_failures": 0, "comparison_failures": 0}].

### Charge-floor build and autonomous continuation (October3)

Candidate committed as09ea80be9e5bdc9467bdda1c669c0a1b7f5b5444. Fresh clean build
`.worktrees/native-calibration-fine-grid-nand-charge-floor-build` completed; runner
19b3b15446fbe0695e608a932dc56e756b256969427a6b3c25b1f59ddf34911e.
Independent reviewer verified exact commit, clean tree, embedded root, executable,
inputs, release log and three rejection smokes. Same review remains open pending
terminal screens, exact production591 replay and resource/admission evidence.
No official44 run, final review approval or v2 record exists yet.

Operator handoff: `target/calibration-fine-grid-nand-charge-floor-r2-44-handoff`.
Six legacy archive checks copied with explicit inheritance and three byte-identical
primitives; fresh APFS archive preparation passed. No approvals were inherited.
Detached CPU-only continuation PID10605/guard10606 waits for a fully passing4e18
screen, then runs exact production591 replay and final measured storage estimate.
See queued-production-replay-state/completion/log; six awake hours waiting cap.
It cannot launch an official run. Frozen production verifier3215bb1d/source binding
remain unchanged. Full392 archive helper prepared in research folder but not run.

Storage cleanup completed: nine superseded diagnostic archives,7,589raw copies /
3,777unique hashes retired with per-archive raw-removal-manifest.json before deletion.
Every retained non-raw artifact and original seal reverified. Current screens,
fixed-policy255 live data, official43,32/37 and week-one untouched. About 9.6GB net
freed while screens continued;466.3GB free at completion. Record/script under
`target/storage-cleanup-20261003`. My first parser refused structured SHA entries
before deletion; actual file hashes matched. Corrected parser verifies hash, size,
kind and symlink target; failed attempt/correction preserved. No evidence corruption.

Next: complete screens and queued replay; inspect actual outputs and exact diagnostic
convergence match; archive/compress completed data, retire further superseded raw
only with manifests as needed for unchanged storage reserve (~499GB provisional).
Finalize same independent review/v2 record, fresh real preflights/issue/readiness,
record standing authorization, detached official44 plus Mac monitor. Do not claim
success from a pilot or process exit alone. Active goal remains incomplete.
Mac monitors both watching. Mac reported battery power during this interval; sleep
guards still exist, user reminded to reconnect power and keep lid open. Check live
power/process state; wall time includes substantial gaps, not an awake-time ETA.

Live read 2026-10-03T19:37:29.554780+00:00: [{"candidate": "4e20", "native": 1943, "validated": 215, "native_failures": 0, "comparison_failures": 0}, {"candidate": "4e18", "native": 1745, "validated": 193, "native_failures": 0, "comparison_failures": 0}].

### Storage follow-through while screens run (October3)

Retired four additional superseded NAND spacing/pivot/integration diagnostic raw
sets after verifying both retained known10 charge pilots pass.3,652copies /
1,820unique hashes,12.26GB logical;~4.1GB net freed during ongoing screens.
All original non-raw evidence and seals verified; manifests precede removal.
`target/storage-cleanup-20261003/superseded-nand-raw-result.json`. Current charge
screens, known10, charge-floor diagnosis, official43 and accepted32/37 remain full.
Cleared only DEV's rebuildable target/debug/incremental cache with no active Cargo;
about1.2GB net extra free. Kept binaries, verifiers, check logs and every build tree.
Current free~469.9GB before further screen growth; final reserve still pending.

Prepared `verify-production-replay.py` in44handoff. It requires terminal392/591,
all3,528native exits, exact591-case diagnostic/production convergence equivalence,
no diagnostic override fields, pinned source/build/profile and full-check log
identities/counts before writing verification.json and portable replay evidence.
Not run yet; queued PID10605 still waits for complete4e18 screen. No official run.

Live read 2026-10-03T19:43:27.289174+00:00: [{"candidate": "4e20", "native": 2120, "validated": 235, "native_failures": 0, "bad_cases": []}, {"candidate": "4e18", "native": 1922, "validated": 213, "native_failures": 0, "bad_cases": []}].

### 4e18 rejected; tighter4e20 implementation checked (October3)

The4e18full NAND screen failed7/0/0 levels1/2: smooth-current difference18.67127uA
at-8.333330909ps, above the unchanged budget. It is rejected. Its queued replay
PID10605/guard10606 was retired before dispatch, with retirement record in the
old44handoff. No production replay, final review approval, v2 record or official
run was produced for91c2266. Both native diagnostic screens continue unmodified.
The4e20candidate passed the same condition (one-sided smooth difference24.39nA)
and remains the selected provisional candidate; its full392pass is not yet known.

New fixture reference-profile-r2-calibration-fine-grid-nand-charge4e20-provisional.json,
SHA27ae17e0b13f13044de0e88b2a864912cb1baab534ff3ff42fd63ee48c2da06a;
policy nand_klu_charge4e20_edf_charge2_v3. NAND CHGTOL4e-20/KLU only; other cells,
all limits, waveforms and comparisons unchanged. All earlier profiles including
91c2266 retain behavior. Amendment calibration-nand-charge-floor-v2.md records
rejection and the tighter candidate. No held-out activity.

Test-first focused-nu_wq6h8 rejected the unregistered new profile as expected;
focused-z7nbpf96 passed the846-deck new profile regression. Shared helper also
checks the earlier4e18profile. Runtime regression rejects4e18observations for
4e20binding. Full tools/check PASS full-rat6wx2_:1,103Rust passed,13ignored;
30Python passed,3skipped; formatting/whitespace passed;455existing warning
headlines. No substantive code changes after full checks.

Separate target/calibration-fine-grid-nand-charge4e20-r2-44-handoff prepared25
operators;14fake operator tests passed. Six archive proofs inherited explicitly
through identical primitives; no build/review/approval/result record copied.
New replay target will be target/nand-charge4e20-production-replay591-20261003.
Old4e18handoff/build/snapshot retained. Research archive/compression helpers
updated to preserve both terminal screens honestly and target the4e20replay;
none has executed yet. Next: commit checked candidate, pin new verifier/source,
fresh clean build, complete4e20screen and exact production591, measured storage,
finish same independent review/v2/preflight, then detached official44 under
standing user authority. Official44label remains unconsumed; active goal remains
full successful calibration, not these pilots.

Live read 2026-10-03T20:48:30.569913+00:00: [{"candidate": "4e20", "conditions_checked": 314, "validated": 314, "failed_coordinates": []}, {"candidate": "4e18", "conditions_checked": 293, "validated": 292, "failed_coordinates": [[7, 0, 0]]}].

### October 4 — multiplexer fixes ready for combined integration

Implemented on `cell-current-mux-recovery`: commits `2faf521f1` and `7c771875d`
are required together. Final profile `reference-profile-r2-calibration-fine-grid-mux-timing-provisional.json`,
SHA `ac65277c420207e6bf7f10c1eee9113c453acf77d0b021402a6ecba1d9b02026`.
Multiplexer CHGTOL is 8e-22 C; isolated, independently unique crossings retain
their timing landmark instead of being replaced by sampling-sensitive minima.
All raw values and pass limits remain; old profiles retain their behavior.

Exact-profile replay PASS 603/603, no test overrides: 83 multiplexer conditions
using 747 verified native calls, plus 520 other-cell conditions. All four known
failure points pass. Other-cell raw metrics are identical; 15 timing reports
change and still pass. Standalone 2e-22 and 8e-22 candidates were rejected after
broader screens found regressions; their evidence and partial work are retained.
Full check `full-kgas7dck` PASS: 1,107 Rust and 30 Python tests; 13 ignored,
three skipped; formatting/whitespace passed. Independent software review approved
with no actionable findings. See `docs/development/calibration-isolated-crossing-timing.md`
and `docs/benchmarks/results/2026-10-04-cell-current-mux-charge8/README.md`.
Raw evidence and verifier copies are retained locally; portable text/hash indexes
are versioned. No raw cleanup, held-out generation or official restart occurred.

Next: integrate both commits with the separately implemented runtime improvements,
check the combined source, then prepare the required clean build, exact-profile
measurement review and real readiness/resource admission under a fresh run label.
The user deferred restart until both sets of changes are ready. This sampled
screen is not a full 4,116-condition calibration or held-out acceptance pass.

## October 4, 2026: attempt 44 stopped; pooled calibration attempt 45 running

At the user's request, official attempt `calibration-20261003-r2-44` was stopped
with SIGTERM after 12,914 of 37,044 calls (label consumed; runner published its
own `blocked: interrupted` summary; evidence untouched; its two alert jobs were
retired with `user-stop-20261004.json` in its handoff). Reason: speed. Only
13,020 of the 37,044 canonical decks are distinct, only two children ran at a
time, and a ~2.5 s `git status` code-identity check bracketed every pair.

Branch `cell-current-fast-calibration` adds the exact fast profile (`ab9b99c1…`,
4e-20 numerics unchanged): four queued workers, eight-condition windows, one
code-identity measurement pair per window, concurrent per-window validation and
in-attempt reuse of byte-identical decks with every per-request check re-run.
See [pooled execution](docs/development/calibration-pooled-execution.md).
Commits `f1f8776fb` and review fixes `411632533`. `tools/check full` passed twice
(final: 1,111 Rust passed, 13 ignored; 33 Python; format/whitespace). One
independent review approved; its three non-blocking findings were fixed and
re-review approved. Open nit: restore the dropped reserved-bytes assertion in the
worker-0 thread-refusal test (test only; deferred to keep the reviewed build).

Official `calibration-20261004-r2-45` started 23:06:48 UTC from clean build
`.worktrees/native-calibration-fine-grid-fast-build` (runner `5308875a…`), handoff
`target/calibration-fine-grid-fast-r2-45-handoff` (scripts made reuse-aware and
tested; storage estimate 115 GB, preflight 353 GB free). Mac alert job
`local.droop.calibration-r2-45-watch` installed; no T3 channel-wake job (the old
one was bound to another thread). At 17 minutes: 2,376 results, 942 native, 0
failures (~9x attempt 44's rate; roughly 4-6 hours total expected).

Next: when it ends, archive with `archive-attempt.py`, write `result.md`, seal with
`seal-archive.py`, and diagnose any failure under unchanged limits. Held-out
acceptance remains separately gated. The fast-calibration worktree has local
untracked test inputs (a `.superpowers` symlink and two R3 files); never stage them.

## October 5, 2026: attempt 45 replaced by attempt 46 with the multiplexer fixes

The user asked that the run include the multiplexer fixes from
`cell-current-mux-recovery`. Attempt 45 (fast profile, without them) was stopped
by SIGTERM at 11,232 returned proofs with no trace/process failure artifacts
(label consumed; `user-stop-20261005.json` and its retired alert job are in its
handoff). Merge `ba3cfc4c1` brings the mux branch in unchanged and adds exact
profile `reference-profile-r2-calibration-fine-grid-mux-timing-fast-provisional.json`
(`f97bccf7…`): mux-timing numerics and decks (mux CHGTOL 8e-22, isolated-crossing
timing) with pooled execution and in-attempt reuse. Full check passed (1,116 Rust,
33 Python). Integration review approved; its archive-provenance finding was fixed
in the handoff (`inherited-for-attempt-46.json`); the cosmetic line breaks in the
pooled-execution doc section are left to keep the reviewed commit.

Official `calibration-20261005-r2-46` started 01:07:50 UTC from clean build
`.worktrees/native-calibration-fine-grid-mux-timing-fast-build` (runner `a2d91a26…`),
handoff `target/calibration-fine-grid-mux-timing-fast-r2-46-handoff`, Mac alert
`local.droop.calibration-r2-46-watch`. Next: archive, write `result.md` and seal
when it ends; diagnose any failure under unchanged limits.

### Attempt 46 blocked (October 5, 04:52 UTC)

Ran 3.2 h (including ~40 min of clamshell sleep after the battery reached 5%;
the Mac is now on AC). 1,686 conditions validated (every condition of events
0-33, including the four multiplexer recovery points), 2 invalid, 2,428 not run.
15,191 calls returned (5,400 native, 9,792 reused). Both failures are new
territory (attempt 44 stopped at event 29), event 34 `clkbuf_16` rise:
34/2/2 failed levels 0/1 smooth-current difference over the unchanged budget;
34/2/6 level-1 native child hit the 120 s timeout (simulated ~9.2 of 18 ns while
same-batch level-1 neighbours took ~11 s; the machine was awake), a hard stop.
Label consumed. Next: diagnose both clkbuf conditions under unchanged limits.

## October 5, 2026: clock-buffer recovery checked; attempt 47 running

Resumed Claude's unfinished clock-buffer diagnosis. Commit `388e8488c` preserves
the rejected KLU candidate and fixes the selected profile: clock-buffer SPARSE,
CHGTOL 4e-20 C, VNTOL 2.5e-7 / 1.25e-7 / 6.25e-8 V. Other cells, physical inputs,
timesteps, accuracy limits and resource caps are unchanged. Quarter-voltage
precision recovered the two curve failures after the charge setting removed
timeouts. The exact production-profile screen passed all 98 clock-buffer
conditions / 336 distinct native decks, with no failures or diagnostic overrides.

Full check `full-ih4qzwge` passed: 1,119 Rust tests (14 ignored), 30 Python tests
(three skipped), formatting and whitespace. Fifteen fake-process operator tests
passed. One independent review approved the exact clean release build and screen
with no actionable findings. Attempt 46 and the completed diagnosis are archived
and sealed under `docs/benchmarks/results/` in the parent checkout; originals
remain untouched. No held-out references or acceptance run were generated.

Under the existing explicit calibration authorization, fresh attempt
`calibration-20261005-r2-47` started at 18:36 UTC from clean build
`.worktrees/native-calibration-fine-grid-clkbuf-precision-fast-build`, commit
`388e8488c`, runner `98c2c2d5…`. Actual v2 review, readiness/provenance, upstream
issue, archive-copy and storage checks passed (257 GB free; 181.7 GB required).
Handoff: `target/calibration-fine-grid-clkbuf-precision-fast-r2-47-handoff`.
The detached runner, sleep guard, Mac alert and read-only convergence monitor
are attached. Next: supervise the full 4,116-condition calibration; inspect the
terminal result, archive and seal it, and diagnose any failure within the existing
limits. The passing clock-buffer screen is not a full calibration pass.
