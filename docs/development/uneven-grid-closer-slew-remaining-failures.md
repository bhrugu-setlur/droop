# Closer-slew pilot: the 10 remaining failures (November 3, 2026)

Status: done. Description from saved rows, chosen after seeing the numbers. No simulator
ran, no model, limit, profile or held-out record changed, and no held-out trace was read.
The user chose this step after the [pilot result](uneven-grid-closer-slew-pilot-results.md).
Not independently reviewed. Scripts and outputs are in
`target/uneven-closer-slew-remaining-diagnosis-20261103-r1`.

Method: the [interior diagnosis](uneven-grid-interior-diagnosis.md)'s numpy copy of the
production blend, run on the pilot's anchor rows, the model's rows and the probe's saved
target rows. It reproduces the recorded prediction at all five failed non-inverter marks,
and the six recorded event 27 averaged-current errors, pilot and production, to within
0.03 uA. The inverter's phase blend has no copy outside Rust, so the inverter points use
their rows and recorded marks only.

## Summary

The 10 fall into three groups. Only one responds to closer slew nodes.

| Group | Points | Closer slews |
| --- | --- | --- |
| A. Mixing two loads, MUX2 event 27 | (27,0,5), (27,0,7), (27,3,2) | no effect |
| B. Timing marks on flat stretches | (3,4,3), (24,3,5), (29,4,3), (29,4,5) | help, not enough |
| C. Inverter | (0,3,3), (0,4,4), (1,4,3) | mixed |

All four points that got worse are in A or C.

## A. Mixing two loads (event 27)

Event 27 is the MUX2 select rising with A0 low and A1 high, so the output rises.

- Each row starts with a burst of current that load does not change. At 11.9 ps it
  carries 3.56 fC before 25 ps at every load. The rest grows with load, so the burst's
  share of the total falls from 9.2% at 16 fF to 5.2% at 32 fF, 3.5% at 50 fF and 1.9%
  at 99.5 fF.
- The blend pairs points by their share of the total. Between two loads that pairs one
  row's burst with the other's later current, and the burst comes out smeared. At
  (27,0,5)'s worst point the target and all four anchors read 110 to 127 uA, and the
  blend gives 64 uA.
- Slew is not the cause. At each load node, a blend over slew alone gives the same
  result from the closer anchors as from the production nodes: within 2.1 uA at the
  worst point and 3.5 uA anywhere, against misses of 63 and 76 uA. There it also follows
  the target closely, 127 against 126 uA.
- The miss grows as the load nodes get further apart: 1.21 and 1.34 times the allowance
  with nodes 2x apart, 1.90 to 1.99 at about 3x to 4x, and 2.48 to 2.76 at 4.7x to 6.3x.
  The target's place between the nodes differs in each case, so this suggests closer
  load nodes would help but does not measure it.
- In the probe, event 27 in the 10-20 ps cell is worst at middle loads: 0.39, 0.84,
  1.21, 1.34, 0.44 and 0.26 times the allowance in load cells 1, 3, 5, 7, 9 and 11. The
  unprobed cells 4 and 6 may fail too. That is a guess from the pattern.
- (27,3,2)'s t10 is the same kind. The anchors' t10 is -15 and -24 ps at 2 fF and +19 ps
  at 4 fF, and each slew-only blend agrees across the two spacings within 0.4 ps. The
  full blend puts it at 21.8 ps, later than every anchor, against the target's -7.1 ps.

## B. Timing marks on flat stretches

- None of the 295 graded marks where 1% of the activity takes under 5 ps fails. All 7
  failed marks sit where 1% takes 5.5 to 79 ps.
- At (3,4,3), (24,3,5), (29,4,3) and (29,4,5) the anchors' own marks, averaged with the
  blend's timing weights, pass at 0.07 to 0.26 times the allowance. The blend's curve
  misses. It is off by only 0.17% to 3.4% of the activity at the target's time, but on a
  flat stretch that moves the mark about 28 ps. In 3 of the 4 the mark lands outside
  the range of the anchors' marks.
- The blend loses activity where positive and negative current overlap: 2.0% to 4.9% at
  these MUX2 points and 15.3% at NAND2 (3,4,3), the most of the 143 graded targets
  (median 0.23%).
- Closer slews helped all four: 2.15 to 1.16, 1.37 to 1.002, 1.37 to 1.02 and 1.42 to
  1.01. Three are within 2.3% of passing. Event 29 (select rising with both inputs high,
  so the output does not change) misses even with slew alone at one load, -21 against
  +6 ps. At event 24 the slew-only blends also differ a lot between its two loads (t90
  189 against 102 ps).

## C. Inverter

- (0,3,3) and (0,4,4) fail t90. The inverter's last 10% to 20% of activity is small,
  about 0.2 of 1.2 fC, and lumpy, so t90 jumps between neighbouring rows. The closer
  anchors' t90 runs from 21 to 84 ps at (0,3,3) and from 78 to 171 ps at (0,4,4). Their
  weighted average misses too (1.02 and 1.73 times the allowance), and at (0,4,4) the
  target, 66 ps, is earlier than all four anchors.
- (1,4,3) fails averaged current. Closer slews took it from 1.69 to 1.24. It was not
  broken down further.

## What this means

Arithmetic on a condition, not a forecast. Each remaining MUX2 failure adds 0.040% to
`r'`, and each inverter or NAND2 one 0.022%.

- If event 27's three cleared, `r'` would be 0.229%.
- If the three within 2.3% of passing also cleared, 0.128%.

Closer slew nodes alone do not reach 0.2% at these points, and group A does not respond
to them. The pilot result's small-sample limit still applies.

## Next step

The user's decision. Options, with the recommendation first:

1. A small closer-load pilot: the same design, with load anchors 1.41x apart around
   the failed, near and other points. It measures whether closer load nodes clear
   group A. It needs new code for load anchors, review, and approval of the exact run.
2. Stop and record the model's limits.
3. Add all five new slews (about 23 h). That helps group B's kind, not A or C.
4. Change how the blend mixes loads, tested first on saved rows with criteria fixed in
   advance. Two earlier blend changes made things worse.
