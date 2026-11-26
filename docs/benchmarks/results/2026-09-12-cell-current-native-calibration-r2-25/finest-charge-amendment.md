# Calibration finest-level charge refinement

This provisional numerical-execution change is within the standing calibration-
fix authorization. Before native use it requires actual independent affected
contract/code review of the clean build, a fresh version-2 binding and an unused
calibration label. No comparison or representation limit changes.

[Attempt 24](../benchmarks/results/2026-09-12-cell-current-native-calibration-r2-24/result.md)
validated 316 conditions. CLKBUF16 falling, minimum slew and middle load, then
failed because the finest trace's internal cluster spans 1.766782 fs, exceeding
the fixed 1 fs isolation bound. The corresponding coarse and middle clusters span
0.224355 and 0.668068 fs and reconstruct successfully. Unchanged production
replay reproduces the failure; all reference, measurement and per-level control
checks pass. The raw records retain the complete drop and numerical recovery.
This evidence does not identify the exact internal source of the wider feature.

Request one additional factor-of-two charge refinement at the finest level:

| Level | CHGTOL (C) | Unchanged VNTOL (V) | Unchanged TRTOL |
| --- | --- | --- | --- |
| 0 | 5e-22 | 1e-6 | 1 |
| 1 | 5e-22 | 5e-7 | 1 |
| 2 | 1.25e-22 | 2.5e-7 | 1 |

Only level 2 changes, from 2.5e-22 C. This is a uniform refinement for every event
and control at that level, with no cell/condition override or tuning loop inside
the runner. The [ngspice 47 manual, section 11.1.4](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
defines CHGTOL as the simulator's charge tolerance. The factor of two is a
provisional numerical hypothesis, not a value prescribed by the manual or a
guarantee of current convergence or narrower sampled clusters. Previous attempts
15/16 used a ten-times tighter finest tolerance and also tightened both coarser
levels; they failed at a NAND2 input corner. This experiment keeps the coarser
calculations unchanged and makes a smaller finest-only refinement. Any native
nonconvergence, old-condition regression or resource failure remains a failure.

Keep RELTOL 1e-5, ABSTOL 1e-12, ITL4 100, Gear integration, 1/0.5/0.25 ps maximum
timesteps, every input/preparation waveform, source/tool identity, analysis and
settling window, grid, duration and resource cap unchanged. Keep comparison and
signature representation revision 9 unchanged, including the 1 fs reconstructed
interval and cluster-width refusal, every retained raw knot, 1 microamp current
limits, 100 fs timing bound, 1e-19 C reconstruction-charge bound, and every raw
charge/energy/voltage/endpoint/activity/control/model check. Do not smooth data,
widen a band, reclassify the failed wide cluster, or change an error threshold.

Exact profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-finest-charge-provisional.json`.
SHA-256 `5212ab4387e328a36cc34bac172b65b5e9e8d10d2563c8ffe5db0b0fdeb0109b`;
4,151,305 bytes. Only the finest `charge_tolerances_c` value changes; its decimal
spelling `1.24999999999999988e-22` preserves exact agreement between the existing
JSON parser and the native/Rust f64 setting. The representation remains
`discontinuous-v9`, model format 2. Older profiles retain exact bytes and behavior.

Software verification must check all 6,804 rendered invocations: exactly 2,268
finest decks differ only in CHGTOL; the other 4,536 decks and every emitted-input
proof remain byte-identical. Admission requires the exact new profile and review.
Observed options must match every level; a finest trace reporting the old charge
tolerance is refused. Changed/unknown profiles, stale reviews and readiness misuse
remain refused. Existing revision-9 mathematical regressions remain applicable
because that implementation is unchanged. Saved native traces cannot establish
convergence at a charge tolerance they did not use; they must not be relabeled
or replayed as newly computed references.

A fresh full native calibration is required, including every earlier condition.
The sixth READY summary is a historical prerequisite, not validation of these
settings. Prior attempts remain BLOCKED and immutable. No accuracy result,
held-out reference, Task 10 acceptance, R3, Docker, provisioning or final-4 action
is included. Held-out acceptance retains its separate freeze and user approval.
