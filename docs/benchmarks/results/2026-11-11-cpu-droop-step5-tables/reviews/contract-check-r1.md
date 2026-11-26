# Step 5 held-out contract and code check, r1 (November 11, 2026)

Independent review of branch `cpu-droop-step5` at `867583fe8` and the frozen folder
`target/cpu-droop-step5-20261111/held-out-1` (contract sha256 `43c0e0e1…6b0d`). Nothing was
edited, staged or committed; no held-out deck was run; nothing was written in `held-out-1/`.

## Verdict

Changes required (small). The frozen point draw does not follow its stated rule on the
`dfrtp_1` load axes (P2-1). Everything else I checked holds. After `draw` is fixed and the
points are refrozen (or the user explicitly accepts the linear rule as built), it is ready to
ask the user to approve the run.

## Findings

**P2-1 `tools/cell_char/run.py:331`: ratio-spaced axes are never detected.**
`np.allclose(np.diff(values), values[1] - values[0], rtol=1e-9)` keeps numpy's default
`atol=1e-8`, which is far larger than any slew (~1e-11 s) or load (~1e-14 F) difference, so it is
always true and `by_ratio` is always False. All 12 `dfrtp_1` load axes are geometric
(`table.py:33-34`), but points are drawn uniformly in linear load and the margin is measured in
linear units. Effect on the frozen contract:
- 5 of 32 `dfrtp_1` points are closer than a quarter of the log spacing to a grid load:
  h12 0.243, h20 0.201, h23 0.219, h32 0.246, h37 0.223.
- 21 of 32 `dfrtp_1` points fall in the top load interval (about 38–98 fF for the main classes)
  and 1 in the lowest (2.3–5.8 fF). In log terms each interval is a quarter of the axis.
- Every point keeps at least 0.2516 of the linear spacing (bilinear weights 0.25–0.75), so they
  are still real interpolation tests. The problem is that the contract does not match its stated
  rule, and light loads are under-sampled. No unit test covers `draw`.

Smallest fix: pass `atol=0` in that call (or decide like `table.axis`:
`values[-1] / values[0] > table.RATIO_SPACING`), add a test that a geomspace axis of ~1e-15 F
values counts as ratio-spaced, commit, and freeze a new folder (`held-out-2`) from the same
build-3, with the seed stated before drawing. Leave `held-out-1` unrun as a superseded record and
repeat the contract check on the new folder. No reference exists, so refreezing is not tuning.
The alternative is to keep `held-out-1` and amend the design note to the linear rule (uniform in
linear value, weights 0.25–0.75). That changes the stated rule after the draw, so it needs the
user's explicit OK.

**P3-1 `run.py:420-467`: `check` does not confirm the run used the frozen decks and simulator.**
The contract has no deck hashes. The decks do regenerate byte for byte from the contract and
commit (confirmed). `simulate` writes `held-out-1/ngspice.json` at run time from whatever
`ngspice` is on PATH (`run.py:166-170`, `194-196`), and `check` never compares it with
`contract['ngspice']`. `simulate` also runs any deck without `status.json` (`run.py:192`), so an
interrupted run could be resumed without trace, despite the "no resume" rule. Fix: in `check`,
compare `ngspice.json` with `contract['ngspice']` and each deck's hash with a regenerated deck
(or with the anchors below), and keep a record of the single run invocation (start, end, log)
as the accepted run did.

**P3-2 `tests/test_cell_char.py`: `draw`, `freeze`, `validate` and `check` have no tests.**
The held-out judge will run for the first time on real references. A bug found then would mean
changing the judge after seeing data. I traced `check` by hand and found no error. A short
synthetic test with fake raw files would cover this cheaply: pass, fail, unresolved timing →
invalid, levels disagree → invalid, missing status → invalid, FAIL taking precedence over
INVALID.

**P3-3 `tools/cell_char/signal.py:167-173`: rule for a near-quiet prediction differs slightly.**
The accepted code (`src/cell_current/metrics/proposed_acceptance.rs:699`) fails timing when the
reference is eligible and the prediction's activity is ≤ 0.02 fC. Here it fails only when the
prediction's activity is exactly zero. This does not matter for this set (the smallest
calibration reference activity is 0.91 fC, class 17). A one-line check on the prediction's
activity would make it exact.

**P3-4 `docs/development/cpu-droop-step5-design.md:118`: one number is off; two experiments
have no record.** "charge agrees within 0.8%" at the five CPU tool-check points: the worst is
0.96% (p3, `edfxtp_1` clock rise: tool 3.875 fC, accepted 3.912 fC). The ratios are as stated
(max 0.238, averaged current). Two calibration-side experiments cited in the note (aligning on
activity mid-time: 22 → 148; the accepted clock-buffer settings giving 0.05 nA) have no files in
the data folder, so I could not check them. Neither affects the frozen contract.

**P3-5 `tools/cell_char/deck.py:25-27`: the precision check varies only the time step.**
The accepted ladder also tightened `vntol`, and the accepted decks used per-cell options
(flip-flops `chgtol=2e-20 trtol=0.5`, clock buffer a quarter `vntol`). Step 5 uses the
inverter/NAND option set for every cell. The exact `clkbuf_16` corner match and the 0.13
`edfxtp_1` corner match suggest this does not matter here. The result should still say that
solver tolerances were not varied.

## The six questions

1. **Frozen contract: holds, except the log-margin rule (P2-1).**
   - The contract hash is `43c0e0e1…`. There are 48 points: 2 per class, and 4 for classes 6–9.
     Classes 6–9 are the `dfrtp_1` CLK rise/fall classes where Q does not change (stored 0 with
     D=0, stored 1 with D=1), which are the four main clock classes. The seed is 20261111. Rerunning
     `draw` with it reproduces all 48 points bit for bit.
   - Every point is inside its class grid, and the linear margin is at least 0.2516. On
     ratio-spaced axes the log margin is not at least 0.25: the worst is 0.201, at 5 points.
   - All 48 prediction hashes match. Each prediction equals `table.blend` of build-3's tables bit
     for bit. `src/char_tables.rs:146-171` uses the same weights and summation order. I did not
     run it on the real tables.
   - The hashes of the plan, build report, `tables.json` and `tables.bin` match
     calibration-3/build-3. `tool_commit` is `867583fe8b2f…`. The contract was written 17 s
     after the commit, and the current clean tree regenerates every point, prediction and deck
     byte for byte.
   - `held-out-1` has no `trace.raw`, `status.json`, `run.log` or `ngspice.json`.

2. **Limits and measures: faithful.**
   - These all match `combined-proposal.md` and `compare_curves`
     (`proposed_acceptance.rs:648-760`), with inclusive limits:
     - energy: the charge difference over 0.1·max(A, 0.1 fC), which equals the 1.8 V energy rule;
     - excess energy;
     - integrated |error| ≤ 0.2·max(A, 0.1 fC);
     - averaged current ≤ max(10 µA, 0.2·P);
     - timing ≤ max(20 ps, 0.1·(t90−t10)) when eligible;
     - quiescent ≤ max(0.1·|Iq|, 1 nA);
     - activity floor 0.02 fC;
     - k_base 10, with unresolved timing → invalid.
   - The integrals are exact across jumps. I traced the duplicate-time cases in `cumulative`
     and the left/right limits and zero-crossing area in `_segments`. The 10 ps averages are exact
     window integrals, sampled on a 0.25 ps grid of centres. The accepted code takes the
     continuous maximum and measures P against B rather than the averaged B. The differences
     are at most nA in P and about 0.02 of the allowance in the maximum, which is negligible.
     Timing interpolates the cumulative activity linearly inside segments of ≤ 0.25 ps, at most
     0.0125 of the 20 ps floor.
   - The [-2, 10] ns window is not a problem for this comparison. Predictions and references use
     the same window and the same quiescent definition, and the density check passed under it.
     On calibration-3's 388 level-0 traces:
     - current in [-2, -1] ns varies by at most 0.11 nA;
     - charge after 10 ns beyond the final level is at most 1.7e-19 C, under 1% of the
       0.02 fC floor;
     - activity is at least 12× the k_base threshold everywhere (tightest in class 17).
   - Two caveats:
     - The final level still drifts by up to 0.17 of the quiescent allowance between [9, 10]
       and [10, 11] ns (class 14). So "quiescent" here is the mean of the window's last
       nanosecond, not settled leakage.
     - The "before" quiet check uses [-3, -2] ns (`run.py:225`), while the initial level is
       measured over [-2, -1] ns.

     Say both in the result. No change needed.

3. **Held-out rules: sound (see P3-1 and P3-2).**
   - `check` covers:
     - both levels required;
     - precision ≤ 0.1;
     - output logic at −1 ns and +10 ns;
     - quiet-spread windows;
     - unresolved timing → invalid;
     - PASS/FAIL/INVALID, with FAIL over INVALID (conservative);
     - prediction hashes rechecked before use;
     - the report written only once.
   - All 96 held-out decks and all 452 calibration-3 decks regenerate byte for byte from
     `deck.py`. A held-out deck differs from a calibration deck of the same class only in the
     header comment, the event ramp and the load capacitor. The staged sources in both folders
     match the pinned hashes.
   - I traced the `dfrtp_1` preparation for all 12 classes. Each reaches the right CLK, D and
     RESET_B levels and stored bit. The last move is at 6 ns or earlier, at least 13 ns before
     the event. The expected Q matches the Liberty function.

4. **Calibration claims: right.**
   - build-3: invalid 0, precision 0.00031 (64 corner pairs), storage 0.0165, density worst
     0.962 (`inv_6` rise), 0 failures, 0 unresolved, 20 of 20 classes.
   - build-1 (1 ps steps): storage 0.200. Density worst 22.2 (`buf_4`), 99 failures. `inv_6` and
     `clkinv_16` worst 2.90. The three excluded `dfrtp_1` classes were 11.6, 4.6 and 3.6.
   - build-2 (0.25 ps steps, 17 points): storage 0.016, and `buf_4` still 2.20. build-3 drops
     `buf_4`. All as reported.
   - No held-out-like data informed these choices. File times: toolcheck 11:50, build-1 11:55,
     build-2 12:13, build-3 12:25, commit 12:41:06, contract 12:41:23. Only calibration
     leave-one-out and accepted-model comparisons for other cells were used. `estimate-2/` holds
     step-4 events built with build-3's tables and no references.

5. **Tool check: supported.**
   - toolcheck-grid passes. `clkbuf_16` at the accepted corner gives 36.534 and 40.986 fC with
     every ratio ≤ 0.0003. `edfxtp_1` is within 0.129.
   - toolcheck at the five CPU points: every ratio is ≤ 0.238 except quiescent at the three
     `clkbuf_16` points (9.28, 1.42, 1.31).
   - The accepted curves there are step functions. Their long flat segments before and after
     the pulse carry −9.23/+4.84 nA (rising) and about 1.4/0.7 nA (falling). The tool's
     simulations and the accepted model's own stored corner simulations give 0.040–0.050 nA.
     For the falling points, the accepted curve's end values are themselves 0.040/0.050 nA. So
     the mismatch sits in the blended long segments, which this tool's window-mean measure reads
     as quiescent. That supports "comes from the accepted model's blending", at about 1e-6 of
     the peak.
   - `toolcheck-report.json` records `passed: false`. The design note says so.

6. **Other points that bear on the held-out result.**
   - The held-out set tests the tables' interpolation against references built with the same
     deck rules, so it cannot catch an error shared by both. That rests on the tool check
     (`clkbuf_16` and `edfxtp_1` only) and the output-logic checks. Say so in the result.
   - `buf_4` and three `dfrtp_1` classes (about 1.9% of charge) stay rough. Estimate 2 should
     say so.

## How I checked

- Read `AGENTS.md`, the design note, `git show 867583fe8`, `combined-proposal.md`,
  `compare_curves`, `averaged.rs` `continuous_peaks`, `trace.rs` endpoint rules, and the
  accepted profile and native decks.
- Read-only Python (`python3 -I -B`, scripts kept in my own scratch folder):
  - reproduced the 48 draws from the seed;
  - rechecked the hashes of contract inputs, predictions and staged sources;
  - recomputed every prediction with `table.blend`;
  - regenerated all 96 held-out and 452 calibration-3 decks;
  - traced the preparation recipes;
  - summarized the build-1/2/3 and toolcheck reports;
  - measured settling and activity margins on 388 calibration-3 traces;
  - compared quiescent levels between the accepted curves and the tool traces.
- `python3 -B -m unittest discover -s tests -p 'test_cell_char.py'`: 11 passed.
  `cargo test --quiet --lib char_tables`: 2 passed. No `__pycache__` left; `git status`
  unchanged.
- No ngspice was run, and nothing in `held-out-1/` was touched.

## Hash anchors for held-out-1 at review time

Run from inside `held-out-1/`:

- `contract.json`: `43c0e0e1ee3ac30de6512e22aa2bd1846fc85c58aba8570fe62a6ab5b9536b0d`
- decks: sha256 of the lines `<sha256> jobs/<name>/deck.cir` (one space, names sorted):
  `7df34ff46fe25361695f5b7fd51783b70198895de8381ed8f3b519a9fbb3301c`
- staged sources: `find sources -type f | sort | xargs shasum -a 256 | shasum -a 256`:
  `71429ee057a434a0fee76d9169041f1d1d8f82089cc68a3c2842fbf7d38e2df1`
- predictions: `shasum -a 256 predictions/hNN.bin` for h00 to h47 in order, then hashed:
  `807c584e1107a8e39f834eab3e40963dc2ad98e219bba34d948a622e1a85c35f`
