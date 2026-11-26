# CPU droop step 5: transistor-level currents for the next cells (design, November 11, 2026)

Status: done. The user approved going ahead with step 5 on November 11 ("ok proceed"), after
the step-4 result named `dfrtp_1` and the clock-balancing inverters as next, and approved the
held-out run separately. Results: [the tables and their held-out check](../benchmarks/results/2026-11-11-cpu-droop-step5-tables/result.md)
(PASS, 48 of 48) and [estimate 2](../benchmarks/results/2026-11-11-cpu-droop-estimate-2/result.md)
(worst dip unchanged at 6.87 mV).

## Goal

Replace the rough library triangles with currents from transistor-level ngspice for the cells
that matter most in [estimate 1](../benchmarks/results/2026-11-10-cpu-droop-estimate-1/result.md),
run step 4 again, and report how the answer changes.

## Cells and events

Counted from estimate 1's run (every rough event of these cells, by event class):

- `dfrtp_1`, the CPU's other flip-flop (1,612 instances): 22% of all charge. 15 event classes
  occur. Four clock-edge classes where the output does not change carry 98.9% of its charge.
  Clock slew 35–78 ps; output load 2.5–89 fF.
- Clock-balancing cells, whose outputs drive no wire (the layout tool adds them to balance the
  clock tree): `bufinv_16` (39; 3.5% of charge; a 5.4 mV spot), `clkinv_16` (5; the 5.93 mV
  falling-edge worst) and `inv_6` (15; a 5.92 mV spot). Rise and fall only; input slew
  37–172 ps; load zero.
- The next two by charge: `buf_4` (1,356; 1.8%; slew 25–1,094 ps, load 3–363 fF) and
  `clkbuf_8` (49; 1.4%; load zero).

Together they carry 87% of the rough charge and every rough clock spot within 25% of the
worst dip. All 25 event classes of these cells that occur in the run are characterized; other
cells and classes keep their rough triangles (about 4% of all charge).

## Method

A new tool, `tools/cell_char`, does for any cell what the five-cell work did by hand, with fixed
rules:

1. Inputs. The cells' transistor netlists come from the same upstream commit as the five cells
   (`cda3df2a` of `skywater-pdk-libs-sky130_fd_sc_hd`; `clkbuf_16` downloaded again matches its
   pinned hash). They use only the two device models already pinned. Same Liberty file. Every
   file's hash is recorded.
2. Event classes and expected outputs come from the Liberty functions, as in step 1.
3. Decks follow the accepted model's conventions: one ideal 1.8 V source feeding VPWR and VPB,
   whose current is the cell's supply current (drawn current positive); VGND and VNB grounded;
   ideal linear input ramps whose full length is slew / 0.6 (the library's 20–80% thresholds),
   centred on the event; a grounded load capacitor; `.temp 25`, typical models; gear
   integration with the accepted level-0 tolerances and a 0.25 ps maximum step. The event is
   at 19 ns.
4. Preparation. Combinational cells start at their pre-event inputs. Flip-flops follow a fixed
   recipe: start in reset, release it, store the wanted bit with a clock edge, then set the
   clock level, the other inputs and finally the reset level, 1 ns apart, all before 10 ns.
   Every trace must show the expected output before and after the event, and quiet supply
   current before it, or it is invalid.
5. Grid. Per class, the CPU's own slew and load range for that class, widened by 10%. Five
   points on each axis that varies (spaced by ratio when the range spans more than 4 times);
   one load point when the load is zero.
6. Curves. Supply current from −2 to +10 ns of the input's 50% crossing, stored as the mean
   current in each 1 ps step (Droop's step), so every curve keeps its exact charge.
7. Interpolation. Point by point, linear in slew and load between neighbouring grid curves (the
   five-cell design's original rule). The accepted model needed peak alignment across the
   library's wide ranges; these ranges are narrow.

## Checks

Limits are the accepted model's (contract `cc5d6dea`; see
[combined-proposal.md](acceptance-contract/combined-proposal.md)), with A the reference's
activity ∫|I − B|:

- total and excess energy error ≤ 10% × 1.8 V × max(A, 0.1 fC);
- integrated absolute current error ≤ 20% × max(A, 0.1 fC);
- error of the 10 ps-averaged current ≤ max(10 µA, 20% of the reference's averaged peak);
- t10, t50 and t90 within max(20 ps, 10% of the reference's t90 − t10), when timing is eligible;
- quiescent ends within max(10% of the reference, 1 nA).

Calibration side (no held-out data):

- Precision: each grid's corner points also run with the maximum step halved; the two runs must
  differ by at most a tenth of every limit. Storing a curve as 1 ps means must also stay within
  a tenth of every limit.
- Grid density: each inner grid point is predicted from its neighbours with that point left out
  (twice the real spacing) and must pass the limits. Where it fails, points are added and the
  check repeated.
- Tool check against the accepted model: the tool characterizes `clkbuf_16` and one `edfxtp_1`
  clock class at accepted calibration points; its curves must meet the limits against the
  accepted model's. This tests the deck rules, signs, slew mapping and preparation.

Held-out check, frozen before any reference exists:

- Points: two per class, plus two more for each of `dfrtp_1`'s four main classes (58), drawn with
  a fixed seed inside each class's range and away from grid points.
- Predictions are saved first. References run at the normal and halved step; their difference
  must stay within a tenth of every limit, or the point is invalid.
- Outcome PASS only if every point passes every limit; any failure is reported.
- Before the run: the frozen check file, an independent check of it, and the user's approval.

## Step 4 again

- Events of these classes inside their grid range use the new curves (a new event kind);
  everything else is unchanged.
- `cpu_droop` reads the curve tables through a new read-only module; the accepted model's path is
  unchanged.
- All 444 edges are solved again. Estimate 2 is reported beside estimate 1: worst dip and place,
  the rough clock spots, the charge split and the average current.

## Cost

About 500 calibration runs and 116 held-out runs at about 10 s each: under an hour on six
workers. Raw outputs are about 5 MB each (about 3 GB, kept with the runs, outside git). The
step-4 solve takes about 4 hours.

## Changes made while building (November 11)

These points differ from, or add to, the text above. All come from calibration-side data; no
held-out reference existed when they were made.

- Tool check. At the accepted grid's corner (slew 10 ps, load 0.5 fF), where the accepted model
  returns a stored simulation, the tool reproduces `clkbuf_16` exactly (36.534 fC rising,
  40.986 fC falling, every ratio 0.000) and `edfxtp_1`'s clock rise within 0.13 of every
  allowance. At five CPU points (the worst-dip buffer rising and falling, a typical falling
  buffer, the two commonest `edfxtp_1` clock classes) charge agrees within 1% (worst 0.96%) and
  every energy, shape and timing ratio is at most 0.24. The standby-current limit fails at the three
  `clkbuf_16` points: the accepted model's blended curves carry −9.2 to +4.8 nA there, against
  0.04–0.05 nA in the simulations (and in the accepted model's own stored simulations). The
  accepted clock-buffer simulator settings (no device bypass, tighter voltage tolerance) give
  the same 0.05 nA and the same charge to 0.0001 fC, so the difference is the accepted model's
  blending, about a millionth of the current peak. Records: `experiments/strict-settings` and
  `experiments/align-attempt1.txt` in the step-5 data folder.
- Storage. 1 ps means lost up to 0.20 of the integrated-current allowance on the tiny-current
  `D`-pin classes (build 1). Curves are stored as 0.25 ps means (the simulations' largest step);
  the worst storage error is then 0.016.
- Grid density (build 1). The four clock-load inverter classes (`clkinv_16`, `inv_6`) failed with
  five points (worst 2.9 at doubled spacing): their sharp peaks move with input slew. With 17
  points they pass (worst 0.96). Aligning curves on their activity mid-time before blending was
  tried and rejected: it helped little and made `buf_4` far worse (22 to 148).
- `buf_4` stays rough. Its CPU range spans 43 times in slew and 141 times in load, and it failed
  the density check even with 17 points per axis (worst 2.2). The accepted model needed peak
  alignment for the same reason. It carries 647 pC (1.8% of all charge) in ordinary data
  buffers away from the worst spots.
- Three tiny `dfrtp_1` classes stay rough (the clock edge that stores a 1, and `D` changing
  while the clock is high; 24 pC in all, 0.06% of charge): they failed the density check with
  five points, and refining them is not worth the cost.
- Result: 20 classes (`dfrtp_1` 12, `bufinv_16`, `clkinv_16`, `inv_6` and `clkbuf_8` two each)
  from calibration attempt 3; attempts 1 and 2 are kept as records. The held-out check has 48
  points (two per class, four for each of `dfrtp_1`'s four main classes).
- Precision. Halving the maximum step changed the corner curves by at most 0.0003 of any
  allowance. Only the step is varied; the other solver tolerances are not (they are the accepted
  inverter and NAND settings for every cell, and the tool check and the stricter clock-buffer
  settings show no effect).
- Measures. The window is −2 to +10 ns, not the accepted −8 to +16 ns; predictions and references
  share it. "Quiescent" is the mean of the window's first and last nanosecond; the final value
  can still drift by up to 0.17 of its allowance after 10 ns, so it is not settled leakage. As in
  the accepted code, an active reference with a quiet prediction fails timing.
- Held-out freeze. The first frozen set (`held-out-1`, contract `43c0e0e1`) drew ratio-spaced
  load axes as if evenly spaced (a tolerance default in the drawing code), so five `dfrtp_1`
  points sat closer than a quarter step to a grid load and light loads were under-sampled. The
  independent contract check found it before any reference existed. It is kept unrun as a record
  and replaced by `held-out-2` (same build and seed, fixed drawing, deck and simulator
  fingerprints in the contract). A frozen folder runs once: it refuses to start with another
  ngspice or after any earlier start, records the tool commit, and the check needs the finished
  run record and unchanged staged sources (contract check r2's optional points).
- The held-out check compares the tool with itself at new points: it cannot catch an error shared
  by the tool's deck rules. That rests on the tool check against the accepted model.

## Follow-up 1 (November 11, after estimate 2)

Estimate 2 left the highest rough spot at a data buffer, `place2563` (`buf_12`, 84% of the worst
dip), and the falling-edge worst at a rough `inv_16`. The user said "ok proceed" to modelling
them next. Both use the same tool, rules and limits:

- `buf_12` (7 instances; rising input 312–680 ps into 348–439 fF): two classes on 5 × 5 grids.
  Its falling class failed the density check (worst 1.63 at doubled spacing, between slew
  points), so it has 9 × 9. `inv_16` (9 clock-load instances, no load): two classes, 17 points.
- Calibration attempt 2 passes every calibration-side check: precision 0.0003, storage 0.013,
  grid density 0.84; attempt 1 is kept.
- Held-out check: two points per class, four for `buf_12`'s rising class (10 points, 20
  simulations), frozen before any reference, independently checked and run once with the user's
  approval.
- Estimate 3 solves the CPU with one table set holding all 24 classes (`merge-tables`).

## Follow-up 2 (November 12, from step 6's calibration)

Step 6's calibration edge agreed with transistor-level ngspice wherever the block's cells use
the accepted model or tables (worst dip 6.85 against 6.79 mV, same node and time), and missed
only at rough pulses: the unloaded clock-load `clkbuf_16` (`clkload7`, 20% low) and three
unloaded `clkbuf_1` (12% low). The frozen edges also carry rough `mux4_2` select changes, and
the falling edge's worst node is `clkload7`. Asked how to proceed, the user chose "Model rough
parts first". Same tool, rules, limits and held-out procedure as follow-up 1:

- `clkbuf_16` and `clkbuf_1`, rising and falling input, no load (the events outside the
  accepted model's range are all unloaded clock-load cells): four classes, 17 slew points.
- `mux4_2`: the eight select-change classes with at least 100 events in the CPU (`S0` or `S1`
  rising or falling with all data inputs low; the output does not change). They include
  every `mux4_2` class in step 6's edges. The other 114 classes (under 70 events and 0.7 pC
  each, 6.5 pC together) stay rough. The eight tabled classes draw little charge: 3.4 to
  4.8 fC per falling select (the rough pulses give 5.6 and 10.4 fC) and −0.9 to −0.1 fC per
  rising one; the rough pulses add up to 0.1 mV at a `mux4_2` node in step 6's edges.
- Calibration: attempt 1 (5 × 5) and attempt 2 (9 × 9) failed the density check only for
  `mux4_2`, between slew points (worst 2.15, then 1.55; every load gave the same ratio, since
  the output does not change). Attempt 3 gives them 33 slew and 3 load points (`plan` takes
  separate counts since `a808a0521`) and passes every check: precision 0.0001, storage 0.032,
  density 0.56, 900 simulations. Attempts 1 and 2 are kept.
- Held-out check as before (two points per class, four for the two `clkbuf_16` classes, which
  set step 6's falling-edge worst and `clkload7`), frozen before any reference, independently
  checked and run once with the user's approval. Step 6 then uses one table set with all
  classes.

## What it will and will not show

It will give transistor-level currents for more cell types (five, then two more in follow-up 1;
`buf_4` stayed rough) at this CPU's conditions, checked
at held-out points against the same limits as the accepted model, and show how the droop
estimate changes. It does not meet the five-cell standard: calibration points run at one
precision pair only at grid corners, ranges cover only this CPU, and the held-out set is
smaller. It says nothing about other conditions or cells, or silicon. Step 6 remains the
transistor-level check of a block of the chip.

## Simple Explanation

We simulate more kinds of chip parts transistor by transistor, using the same rules that
built our checked five-part model, but only over the conditions this CPU actually uses. We test
the result against fresh simulations it has not seen, with the same pass marks. Then we redo the
whole-chip estimate with the better currents.
