# Step 7 held-out contract check, r1 (November 16, 2026)

Independent check of `<T7>/held-out-1` (contract `7bddadcc…3561`) against `cpu-droop-step7` at
`68c33a601` (tracked tree clean). No ngspice, `simulate` or `check` ran. Nothing under the
repository or `<T7>` was written. All regeneration went to a scratch folder. No `__pycache__`
was left behind.

## Verdict

No P1. One P2, documentation only (no refreeze). The frozen folder is exactly what the committed
code makes from the named plan, builds and sources.

## Findings

**P2-1 The design does not record the frozen scope.** `docs/development/cpu-droop-step7-design.md`
step 4 promises a held-out check "of both new table sets … About 210 points". The contract checks
VDD only on `clkinv_8` (`--only`): 108 points, 216 decks. The reason holds. I compared the 36
existing VDD classes directly with `estimate-4/tables` (`a7cbceae…`/`dbdd6ce9…`): axes and curves
are bit-identical. Their keys are exactly the classes that passed step 5 (48/48), follow-up 1
(10/10) and follow-up 2 (28/28). But "Changes made while building" does not mention `--only`,
the 108 points or attempt 3's result (build-3 passes; `clkinv_8` density 0.44 and 0.51). Add one
line before asking for approval. The contract stores only the design's path, so no refreeze.

**P3-1 Leave-out wording.** The design says "the `edfxtp_1` data-pin and two small clock
classes". The list holds 13 of the 14 data-pin classes (6 `D`, 7 `DE`) and one clock class (49).
Class 60 (`D` rise, stored 1) is tabled and checked. The count is 34 + 13 + 1 + 2 = 50.

**P3-2 "1 ps storage" in design step 2.** The tables use 0.25 ps bins (step 5's change). The
contract's `bin_s` equals follow-up 2's.

**P3-3 Indirect reasons in `classes_not_checked`.** The entries say "no build tables it" (48) or
"--only leaves out its rails ['vdd']" (2). The ground reason is only in `builds.vss.left_out`.
The result should quote it from there.

**P3-4 Point spread.** In classes 0 (`bufinv_16` fall), 3 (`clkbuf_8` rise) and 50 (`edfxtp_1`
CLK rise, accepted range), both points fall in the same grid cell. Do not redraw.

**P3-5 Simulator record.** `adopt` copies `ngspice.json`, and `simulate` writes it only when it is
absent. So attempt 3's 16 new decks have no simulator record of their own. Today's binary hashes
to `5845b18c…`, the same as all three attempts and the contract. I did not run it.

**P3-6 What a PASS shows.** `check` reports one outcome, so the result should split it by rail.
The check covers 54 of the 104 ground classes. The 50 left out stay rough and are not validated.
The closest ground class is 60 (0.956 at doubled spacing). The tool is compared with itself, so a
deck-rule error shared by both would not show.

## What I verified

1. **Design match.** The plan has 104 classes. VSS has 54 tabled classes, 2 points each (108).
   VDD has 38 tabled classes; only 102 and 103 are checked, and their 4 points carry both rails,
   so there are 112 predictions. The 66 accepted-model classes stay off VDD (`--skip-variants`).
   The 50 unchecked classes are exactly `leave-out-vss.json`. Seed 20261116, no extra classes.
   Every draw is inside its axis and at least 0.25001 of the local step from grid values (log
   space on ratio axes). Zero loads are exactly 0.
2. **Predictions first.** Each job folder holds only `deck.cir`. There are no run records. All 112
   prediction hashes match. I recomputed the bilinear blend with my own reader of `tables.bin`;
   it matches every file on both rails (difference ≤ 4e-16 relative).
3. **Decks.** Each held-out deck differs from calibration-3's deck of the same class and level
   only in the header, the event pin's ramp and `C_LOAD`. Ramps are slew / 0.6, centred on 19 ns.
   Every deck saves `i(v_vgnd)`, ties VNB through VGND's source, and runs at 0.25 ps (L0) or
   0.125 ps (L1). Staged sources match the contract, the plan and `fixtures/cell-char/sources.json`
   (`e44449fb…`). They are identical across all three attempts, so adopting results by deck bytes
   was valid.
4. **Limits and builds.** Limits, deck rules, window, bin and ngspice match follow-up 2's contract
   key for key. The rules differ only by adding "on a checked rail". Both builds name plan
   `6c51396b…` and pass `build_passed`: VDD 38/38 (precision 0.0003, storage 0.032, density
   0.962) and VSS 54/54 (0.0003, 0.037, 0.956). Their hashes match the contract. Rebuilding from
   calibration-3's 4,000 traces reproduced both build reports and table sets byte for byte.
5. **Check code.** VSS uses +`i(v_vgnd)`, the current into ground. Charge balance on the
   calibration traces confirms the sign. Q_vss − Q_vdd changes by +1.800 V per farad of load for
   falling outputs and −1.800 V for rising ones (classes 21, 36, 37, 52). Quiet windows are checked
   only on the point's listed rails. Precision and comparison run per rail. Any problem makes the
   point invalid. The outcome rules equal step 5's. All 28 unit tests pass.
   Nothing makes a run INVALID by construction. Across the 2,366 level-0 traces of checked
   classes, VSS quiet spread is at most 6.3e-10 A (limit 1e-6), activity is at least 1.2 fC
   (floor 0.02 fC), and activity is at least 17 times the unresolved-timing threshold.
6. **Not tuning.** All 50 left-out classes failed attempt 1's ground density check (1.13–17.1;
   `build-vss`, 20:26). `leave-out-vss.json` and `grid-2.json` date from 20:30. `grid-3.json`
   (21:03) follows `build-2-vdd`, where only `clkinv_8` rise failed (1.18). Every other failing
   class got more grid points; no passing class was dropped. The contract (21:16:10) postdates
   build-3 and the tool check. No held-out reference exists. This is step 5's rule.
7. **Regeneration.** `freeze` with the stated arguments, run into a scratch folder, rebuilt
   `held-out-1` byte for byte (same contract sha256).

Not verified: that no earlier draw was made and deleted; the 72.4 pC / 0.23% figure.

Verdict: ready to run once P2-1's line is added to the design (no refreeze).
