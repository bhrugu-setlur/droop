# Step 5 held-out evidence and code review, r1 (November 11, 2026)

Independent review of branch `cpu-droop-step5` at `aa5b294df` (step-5 commits `867583fe8`,
`0754e4d2a`, `d75277cf9`, `aa5b294df` on main `85ff805f0`) and of the data folder
`target/cpu-droop-step5-20261111` (`held-out-2`, `calibration-3`, `build-3`). Nothing was edited,
staged or committed. No ngspice, Docker, deck, full check or release build was run, and nothing
was written in the data folder. `estimate-2/` was not touched.

## Verdict

The evidence supports the PASS. 48 of 48 points pass. I recomputed every point from the raw
traces and saved predictions with my own code, and the committed `check` reproduced
`check-report.json` byte for byte. The run followed its contract. No P1 or P2 findings. The P3
points below are about record keeping and test coverage. None of them changes the result.

## Findings

No P1. No P2.

**P3-1 `result.md:34`: the run approval is stated but not recorded.** The text says only "The
user approved this run on November 11". There is no wording and no time. File times show contract
check r2 was written at 18:47 UTC, `d75277cf9` was committed at 18:49:03 and the run started at
18:49:39. I cannot check when the approval came. Smallest fix: quote the approval message and its
time in `result.md`, as STATUS does for step 5 ("ok proceed").

**P3-2 `result.md:24`: "tool commit `867583fe8`" for calibration attempt 3 is slightly
overstated.** `calibration-3` (plan 17:14 UTC) and `build-3` (17:25) were made before `867583fe8`
was committed (17:41). Contract check r1 regenerated all 452 calibration decks from that commit
byte for byte. I checked one stored grid curve per class against exact 0.25 ps bin means of its
calibration trace (worst 5.9e-12 of the peak). No one has rebuilt `build-3` from the commit.
This does not affect the PASS, which judges the frozen tables by hash. Smallest fix: say "decks
regenerate from `867583fe8`". Or, once the solve has finished, run `build` from a `git archive`
of `867583fe8` in a scratch copy and compare the `tables.bin` hash.

**P3-3 `outside-git.json` and the evidence folder: some kept records are not indexed.** These
files are not committed and not hashed:
- the 96 held-out `run.log` ngspice streams (540 KB in all);
- `held-out-2-simulate.log`;
- calibration-3's decks, `status.json` and `run.log` files;
- tool-check `plan.json`, decks and traces;
- the strict-settings decks.

AGENTS.md retention keeps decks, streams and case records for every measurement. Only
`sha256.json` and `outside-git.json` fingerprint what is kept. All of these files are still on
disk. Contract checks r1 and r2 are hashed but not committed, and they hold no local paths.
Earlier evidence folders commit their reviews (for example `independent-review.md` in
`2026-09-09-cell-current-native-calibration-r2-15/`). Smallest fix, before merge:
- commit the held-out `run.log` files next to `held-out/decks/*/`;
- copy the two contract checks and this review into the folder;
- add the other paths to `outside-git.json`;
- refresh `sha256.json`.

**P3-4 `tools/cell_char/run.py:166-172`: `tool_identity` reports "clean" when git fails.** If
`git` is missing or the tool runs outside a repository, both calls return empty stdout. The
record is then `commit: ''` and `tracked_files_clean: true`. This run recorded the full
`d75277cf9…`, so it was not affected. Smallest fix: `check=True` on both `subprocess.run` calls.

**P3-5 `run.py:455-456, 497-502`: `check` only requires that `run.json` exists.** It does not
compare `decks` with `len(contract['jobs'])` or check `failures == 0`. It also does not record
which tool commit ran `check`. Per-point status checks cover failures, and I reproduced the
report at `d75277cf9`. Smallest fix: copy `run.json` and `tool_identity()` into
`check-report.json`, and refuse if `decks` differs from the job count.

**P3-6 Two new checks are untested.**
- `tests/test_cell_char.py:206`: the fake contract has no `source_files_sha256`, so the new
  staged-source refusal (`run.py:457-459`) never runs. Smallest fix: add one staged file and its
  hash, change the file, and assert `SystemExit`.
- `src/char_tables.rs:243`: `charge` is tested only for one class at offset 0. The new
  `offset % bins` refusal (`:132`) and the index of a second class are not tested. Smallest fix:
  add a second class to `write_tables`, assert its charge, and assert that a misaligned offset is
  refused.

Notes, no change needed:
- `result.md:71`: "142 MB" is 142 MiB (148,992,000 bytes).
- Design note line 5 still says the held-out check "needs its own approval before it runs". That
  is fine while the step is in progress.

## What I verified and how

**1. The run followed its contract.**

Timeline (file birth times; mtimes are the same):

| Time (UTC) | Event |
| --- | --- |
| 17:56:32 | `0754e4d2a` committed |
| 17:56:43 | all 48 predictions written |
| 17:56:44 | contract and 96 decks written |
| 18:47 | contract check r2 written |
| 18:49:03 | `d75277cf9` committed |
| 18:49:40 | `run-started.json` and `ngspice.json` written |
| 18:49:57 to 18:58:05 | traces written (first to last) |
| 18:58:06 | `run.json` written |
| 18:58:27 | `check-report.json` written |

- Nothing in `held-out-2`, `build-3` or `calibration-3` is newer than the check report.
- No held-out reference existed before the predictions:
  - `held-out-1` holds only decks, the contract, predictions and sources.
  - The other trace folders are calibration grids, tool checks on accepted events 34-36 and 44,
    and the strict-settings `clkbuf_16` runs.
  - `build-3` (17:25) predates the freeze.
- It ran once:
  - Every job folder holds exactly `deck.cir`, `run.log`, `status.json` and `trace.raw`.
  - Each `run.log` holds one circuit run, with no warnings or errors.
  - All 96 statuses have return code 0, no timeout, and a trace.
  - The simulate log shows 96/96 done and 0 failed.
  - `run-started.json` and `run.json` agree: same start, 96 decks, 0 failures, commit
    `d75277cf9…`, clean.
- Decks, simulator, sources and predictions:
  - All 96 deck hashes match the contract.
  - `ngspice.json` equals the contract and `calibration-3`. The binary on PATH still hashes to
    `5845b18c…`.
  - All 14 staged sources match.
  - All 48 prediction hashes match.
  - The `plan`, `build-report`, `tables.json` and `tables.bin` hashes match the contract.
- Between `0754e4d2a` and `d75277cf9`, only `simulate`, `check` and `tool_identity` changed in
  `tools/`. `deck.py`, `signal.py`, `table.py`, `draw` and `freeze` are unchanged.
- Each input ramp in the L0 traces crosses 50% within 3.3 ps of the origin. Its 20-80% time
  matches the point's slew to 2e-13 relative.

**2. The check, recomputed.**
- My own code works from the design note's limits, not `signal.py`:
  - exact piecewise integrals on the union of trace samples and 0.25 ps bin edges;
  - 10 ps averages as 40-bin running means;
  - logic and quiet-window validation;
  - ramp timing.
- Results: 48 pass, 0 fail, 0 invalid, all timing-eligible.
  - Worst 0.40141 (h46, `inv_6` A rise, slew 185.8 ps, 10 ps-averaged current). Median 0.11791.
    44 of 48 are at most 0.25.
  - Per-cell worst: `dfrtp_1` 0.2495, `bufinv_16` 0.050, `clkbuf_8` 0.121, `clkinv_16` 0.282,
    `inv_6` 0.401.
  - Precision worst 0.000235, in either comparison order.
- Agreement with `check-report.json`:
  - Same worst measure at every point.
  - Every ratio within 1.0e-5. The largest difference is a timing ratio, from interpolating the
    cumulative curve.
  - Reference charges within 4e-12 relative.
- The committed `check`, from a `git archive` of `d75277cf9`, ran on a scratch copy of the folder.
  The traces were read-only symlinks. It printed PASS 48/0/0 and wrote a report identical byte
  for byte to the original.
- Held-out margins: every point is strictly inside its grid and at least 0.2516 of the local step
  from grid values, measured in each axis's own spacing. That is 48 even slew axes and 32 ratio
  load axes; the zero loads are exactly 0.
- Classes 6-9 get four points each. They are the four `dfrtp_1` CLK classes where Q does not
  change, and they carry 99.2% of the characterized `dfrtp_1` charge.

**3. Evidence folder.**
- `sha256.json`: all 216 entries match by size and hash, and the folder holds no other file
  besides `sha256.json` itself.
- `outside-git.json`: all 599 entries exist with the stated sizes. I hashed 207 of them, all
  matching:
  - every held-out trace, prediction and small file;
  - `tables.bin`;
  - both contract checks;
  - 60 seeded-random calibration-3 traces.
- Every held-out-2 and calibration-3 trace is listed.
- Committed copies are byte-identical to their originals:
  - in `held-out/`: the contract, check report, run records and the superseded contract;
  - all 96 decks and statuses;
  - the calibration plan, build reports (attempts 1-3), `tables.json` and `ngspice.json`;
  - the inputs and the tool-check reports.
- Every number in `result.md` matches the files:
  - calibration: 388 + 64 simulations, precision 0.00031, storage 0.0165, density 324 points
    (median 0.250, worst 0.962), 20 classes (12/2/2/2/2);
  - tool check: grid corner ratios 0.000 and ≤ 0.13; CPU points charge ≤ 0.96% (0.95% of the accepted charge), other ratios
    ≤ 0.238, standby fails at the three `clkbuf_16` points;
  - run times and the held-out table.
- Committed step-5 files contain no local absolute paths, user names, emails, UUIDs or secrets.
  The one `STATUS.md` repository name is older than step 5.
- Claims and limits are stated honestly:
  - this CPU's ranges only, typical/1.8 V/25 C;
  - only the step size varied;
  - a small held-out set;
  - the tool compared with itself, so deck-rule errors rest on the tool check;
  - "quiescent" is not settled leakage;
  - the quiet-window offset;
  - `buf_4` and three classes stay rough;
  - no silicon claim.

**4. Code in `d75277cf9`.**
- `CurveTables::charge` uses the same `corners` (weights and indices) as `curve`.
- `totals[k]` is the sum of curve k times `step_s`, in file order. Its index
  `offset/bins + i·m + j` equals the old `grid_curve` offset now that `offset % bins == 0` is
  enforced.
- By linearity, a blend of totals equals the integral of the blended step curve. The old
  `charge_at` over the PWL pairs gives the same value, since duplicate-time segments have zero
  width.
- On the real tables, the blend of per-curve totals equals the sum of each saved blended
  prediction for all 48 points (≤ 4.2e-16 relative). The class offsets are contiguous.
- The run hardening works as described:
  - it refuses a second start (`run-started.json`) or any `status.json`;
  - it compares the ngspice identity before writing anything;
  - `write_new` uses `x` mode, so a racing second start fails;
  - it records the commit;
  - `check` needs `run.json` and matching staged sources.
- Tests run:
  - `test_cell_char.py`: 15 passed;
  - `test_cpu_droop_tools.py`: 9 passed;
  - `cargo test --quiet --lib char_tables`: 2 passed;
  - no `__pycache__` left, and the tracked tree is unchanged.

**5. What could make the PASS misleading.** I found nothing that does. The PASS shows the
expected thing:
- Held-out points sit at least a quarter step from grid values.
- The grids already passed the density check at twice the spacing (worst 0.96).
- So the PASS confirms the blending and the frozen pipeline at this CPU's conditions, not that
  the deck rules are right.

`result.md` says this plainly and points to the tool check for deck-rule errors.
