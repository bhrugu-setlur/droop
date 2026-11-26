# Documentation

Start with the document that matches your task:

| Document | Use it for |
| --- | --- |
| [Final report](FINAL_REPORT.md) | The project's answer for the CPU, what was checked, the limits and what was left out |
| [Project overview](../README.md) | What Droop does and how to try the checks |
| [Working rules](../AGENTS.md) | Current workflow and measurement boundaries |
| [Current progress](../STATUS.md) | This checkout's state, kept worktrees and large files outside git |
| [Development checks](development/checks.md) | Focused tests, handoff checks and the private test inputs |
| [SKY130 files](sky130-files.md) | The copied SKY130 files left out of the public repository, and where to get them |
| [Public repository](development/public-repository.md) | How the public copy is made from `main` |
| [Evidence logs](development/evidence-logs.md) | The archives' logs, kept out of git by `*.log` until November 25 and 26, 2026, and restored |

### The whole CPU (third milestone)

| Document | Use it for |
| --- | --- |
| [Estimate 6](benchmarks/results/2026-11-26-cpu-droop-estimate-6/result.md) and its [viewer](benchmarks/results/2026-11-26-cpu-droop-estimate-6/viewer.html) | The final whole-chip estimate on both rails |
| [Grid-delivery design](development/grid-delivery-design.md) and [result](benchmarks/results/2026-11-10-grid-delivery-1/result.md) | Cell currents as sources in the grid solver, checked against ngspice |
| [CPU droop design](development/cpu-droop-design.md) | Steps 1 to 4: wiring, activity, events and the first estimate |
| [Step 5 design](development/cpu-droop-step5-design.md) | Transistor-level current tables (`tools/cell_char`) and their checks |
| [Step 6 design](development/cpu-droop-step6-design.md) | The 57 cells around the worst VDD dip against ngspice |
| [Step 7 design](development/cpu-droop-step7-design.md) | The ground side: VSS grid, ground currents, bounce and squeeze |
| [Step 8 design](development/cpu-droop-step8-design.md) | The 28 cells around the worst squeeze against ngspice, the rough ground rule and the hot-spot tables |
| Estimates [1](benchmarks/results/2026-11-10-cpu-droop-estimate-1/result.md), [2](benchmarks/results/2026-11-11-cpu-droop-estimate-2/result.md), [3](benchmarks/results/2026-11-12-cpu-droop-estimate-3/result.md), [4](benchmarks/results/2026-11-16-cpu-droop-estimate-4/result.md), [5](benchmarks/results/2026-11-17-cpu-droop-estimate-5/result.md) | Earlier whole-chip estimates, each superseded by the next |
| Table checks: [step 5](benchmarks/results/2026-11-11-cpu-droop-step5-tables/result.md), [follow-up 1](benchmarks/results/2026-11-12-cpu-droop-step5-followup-1/result.md), [follow-up 2](benchmarks/results/2026-11-12-cpu-droop-step5-followup-2/result.md), [step 7](benchmarks/results/2026-11-16-cpu-droop-step7-ground-tables/result.md), [step 8](benchmarks/results/2026-11-25-cpu-droop-step8/result.md) | The held-out checks of the current tables |
| Block checks: [step 6 run 1](benchmarks/results/2026-11-14-cpu-droop-step6-block-7/result.md) (invalid), [step 6 redo](benchmarks/results/2026-11-14-cpu-droop-step6-block-8/result.md), [step 7](benchmarks/results/2026-11-16-cpu-droop-step7-block/result.md), [step 8](benchmarks/results/2026-11-25-cpu-droop-step8/result.md) | Droop against transistor-level ngspice at the worst spots |
| [Rough-current check](benchmarks/results/2026-11-16-cpu-droop-rough-x2/result.md) | Whether rough currents could move the worst dip |

### Five cells (second milestone) and week one

| Document | Use it for |
| --- | --- |
| [Five-cell result](development/uneven-grid-refined-held-out-results.md) | The accepted model `34d48aab` and its passing held-out test (November 10, 2026) |
| [Five-cell evidence](benchmarks/results/2026-11-10-cell-current-refined-held-out-acceptance/result.md) | Portable, hash-checked records of that test |
| [Five-cell design](superpowers/specs/2026-08-28-cell-current-validation-design.md) | The completed milestone's original requirements; later amendments are in `development/` |
| [Five-cell progress log](../FIVE_CELL_LOG.md) | The milestone's full day-by-day log, as kept on its branch |
| [Five-cell plan](superpowers/plans/2026-08-28-cell-current-validation.md) | Implementation tasks for that milestone |
| [Readiness review](development/readiness-review.md) | The cell-current runner's review record |
| [EDF step spacing](development/calibration-edf-step.md) | Rejected 62.5 fs profile and retained qualification outcome |
| [EDF tighter charge precision](development/calibration-edf-charge2e20.md) | Current 2e-20 C / 31.25 fs candidate and unchanged gates |
| [Longer preparation calibration](development/long-preparation-calibration.md) | Separate full-grid candidate, frozen qualification and storage planning |
| [Source-point recovery](development/calibration-source-point-recovery.md) | Authorized two-arm, four-condition diagnostic with fixed physical inputs and limits |
| [Source-point qualification amendment](development/calibration-source-point-qualification.md) | Promotion of a passing recovery setting and exact 690-condition qualification |
| [EDF half-step spacing](development/calibration-edf-half-step.md) | Rejected 4e-20 C / 31.25 fs profile and retained qualification |
| [Earlier EDF recovery](development/calibration-edf-precision.md) | Rejected 40 fs candidate and retained qualification |
| [Week-one contract](superpowers/specs/2026-08-20-gate-contract.md) | Limits of the original validation |
| [Final decision](benchmarks/results/2026-08-27-week-one-gate-final-4-decision.txt) | The authoritative week-one result |

## Historical material

The plans under `superpowers/`, the early discussions under `provenance/`, and
[PROJECT_HISTORY.md](../PROJECT_HISTORY.md) preserve earlier decisions. Their
old workflow instructions are superseded by [AGENTS.md](../AGENTS.md), including
requirements for Graphify, named models, repeated approvals, and per-step reviews.
The directory name `superpowers` does not require installing or using that tool.

Technical requirements and explicit measurement approvals still apply. Frozen
specifications and files under `benchmarks/results/` are retained unchanged;
do not rewrite them to match current workflow wording or rerun consumed experiments.
