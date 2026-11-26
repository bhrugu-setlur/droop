# Droop status

## Current state — November 26, 2026: finished

The project is finished. The [final report](docs/FINAL_REPORT.md) gives the answer for the CPU,
what each check supports, the limits and what was left out. There is no active development branch
and no next action; possible future work is listed at the end of the report. The latest
whole-CPU estimate is estimate 6 (November 26); the latest run is step 8's frozen check 3, the same
morning.

- **Accepted model** `34d48aab` (five SKY130 cells, 336 of 336 held-out points, November 10):
  [result](docs/development/uneven-grid-refined-held-out-results.md).
- **Whole CPU, both rails**: [estimate 6](docs/benchmarks/results/2026-11-26-cpu-droop-estimate-6/result.md)
  and its [viewer](docs/benchmarks/results/2026-11-26-cpu-droop-estimate-6/viewer.html). Worst VDD
  dip 6.87 mV at a clock buffer; worst ground bounce 15.40 mV and highest traced squeeze 15.65 mV at
  `place2595` (all-edge cap 18.80 mV; only its neighbour `place2589` also has a cap above 15.65 mV).
  Estimates 1 to 5 and the designs of steps 1 to 8 are in `docs/benchmarks/results/` and
  `docs/development/cpu-droop-*.md`.
- **Checks at the worst spots**: the 57 cells around the worst VDD dip (steps 6 and 7) and the 28
  around the worst squeeze (step 8: edges 253 and 230 on November 25 and edge 237 on November 26 as
  new evidence; edge 245 repeated the practice edge) match transistor-level ngspice within frozen
  limits; at the highest traced squeeze ngspice gives 16.40 mV against Droop's 15.65 mV. Step 8
  also corrected the rough ground rule (charge conservation) and tabled the hot spot's `buf_4` and
  `buf_12` rising classes. The council (Claude Opus, GPT Sol, Claude Fable) checked step 8's frozen
  setups before their runs, the viewer's UI, the wrap-up branch's code and the final report.
- **Git**: `main` holds everything (the wrap-up branch `t3/droop-wrap-up-next-steps` merged on
  November 26). `origin` is the private GitHub repository `bhrugu-setlur/droop-archive`; its
  history holds SKY130 PDK and Liberty copies whose licence is an open question. The public
  repository `bhrugu-setlur/droop` gets only export commits of `main` without those copies
  ([public repository](docs/development/public-repository.md)). The local branch
  `cell-current-fast-calibration` keeps the five-cell history with traces; never push it. Its log is
  [FIVE_CELL_LOG.md](FIVE_CELL_LOG.md).
- **Large files outside git** (in `target/` of the `cell-current-inputs` checkout, fingerprinted in
  each evidence folder's `outside-git.json`): the accepted model library
  (`uneven-refined-acceptance-preparation-20261109-r1/candidate/library/`, 2.5 GB), its held-out
  predictions and run raws, the calibration sources' raws (in the `native-*-build` folders), and each
  CPU step's folder (`cpu-droop-20261110`, `cpu-droop-step5-20261111`, `cpu-droop-step6-20261112`,
  `cpu-droop-step7-20261116`, `cpu-droop-step8-20261125`). Week-one evidence stays protected.
- **Private test inputs**: about 255 cell-current tests read the private SKY130 source folder
  (`.superpowers/sdd/2026-08-28-cell-current-validation` in the `cell-current-inputs` checkout, 11 GB,
  not to be published; other checkouts link to it through `acceptance-integration`) and the
  uncommitted `docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md` and
  `fixtures/cell-current/native-readiness-r3-approval.json` (copies in `fast-calibration`). Without
  them those tests skip themselves; with them `tools/check full` runs them
  ([checks](docs/development/checks.md)).
- **Evidence logs**: the archives' indexed logs were added to git on November 25 and 26, all 436
  found unchanged ([note](docs/development/evidence-logs.md)).
- **Checks at the end** (November 25 and 26): `tools/check full` passed with the private inputs
  present (formatting, all Rust targets including 1,212 library tests, 127 Python tests, whitespace);
  a fresh copy without them passes too.

## Kept feature worktrees

All under `.worktrees/` in the `cell-current-inputs` checkout. Retired on November 25 and 26, with
their branches kept and everything they held outside git moved unchanged (with a manifest) to
`target/retired-worktrees-20261125`: `grid-delivery`, `main-integration`, `mux-recovery`,
`calibration-analysis` and `cpu-droop`. This closes the October 5 item.

| Worktree | Branch | Why it is kept |
| --- | --- | --- |
| `cell-current-inputs` checkout | `cell-current-inputs` | Holds `.worktrees/`, the private SKY130 source folder, run records in `target/` (including the accepted model library) and untracked sealed archives in `docs/benchmarks/results/` |
| `fast-calibration` | `cell-current-fast-calibration` | Full five-cell history with raw traces (local only), and the r3 files' copies |
| `acceptance-integration` | `cell-current-acceptance-integration` | The link other checkouts use to reach the private SKY130 folder, and the only copy of the September 25 fine-grid pilot archive (untracked; cited in the five-cell log) |

The `native-*-build` folders (3 registered worktrees and 13 standalone copies) are clean builds of
past runs; they hold run executables and outputs, including the accepted model's baseline. Remove
them only by a cleanup decision that checks the evidence-retention rule.

## Notes

This `main` checkout contains the parser, DC and transient solvers, week-one validation tools,
the cell-current model, calibration and acceptance code, the grid-delivery check, the CPU droop
tools (`tools/cpu_droop`, `tools/cell_char`) and the viewer. Week-one final-4 remains the
authoritative result only for its three frozen networks and inputs; its run label is consumed.
Ordinary development work does not authorize readiness, calibration or held-out acceptance runs,
and consumed run labels are never reused.

Frozen evidence, fixtures, hash-bound specifications and protocol identifiers (formats,
environment variables, labels) keep the project's earlier name; everything else says Droop.
See [working rules](AGENTS.md), [development checks](docs/development/checks.md), and the
[documentation index](docs/README.md).
