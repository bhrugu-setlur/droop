# Droop working rules

Droop is a Rust resistor–capacitor power-grid solver. The project is finished
(November 26, 2026): the five-cell current model `34d48aab` is accepted, and the
whole-CPU estimate on both rails is checked at its worst spots; see the
[final report](docs/FINAL_REPORT.md). Read [STATUS.md](STATUS.md), then only the
code and specifications needed for the task.

## Workflow — updated October 1, 2026

These rules replace older procedural instructions in project plans, guides,
and imported skills. Technical contracts, frozen limits, evidence, and explicit
measurement approvals still apply.

- Complete clear, authorized requests. Inspect, implement, check, and finish
  without asking again to start each step.
- Use one short plan when the work is substantial. Ask only about consequential
  uncertainty in scope, a public contract, cost, authorization, or an irreversible
  action. Continue independent work while a decision is pending.
- Make the smallest coherent change. Preserve unrelated files, staged changes,
  behavior, and evidence. Avoid speculative abstractions and extra tooling.
- No mandatory skills, model consensus, or repeated design and review loops.
  Use history, tools, and delegation only when they materially help.
- Consult Chronicle when past decisions could change the answer. Graphify is
  retired: do not install its hooks, generate graphs, or restore its merge driver.
- Old plan checkboxes describe implementation tasks, not repeated approval,
  commit, or review requirements. Explain a real contract conflict once and
  propose the smallest resolution.
- Use plain language and concise updates. At handoff, report the result,
  meaningful checks, and limitations, with a **Simple Explanation** section.

## Code and Git

- Reuse an isolated feature worktree for substantive implementation, or create
  one from updated `main`. Documentation and trivial configuration may be edited
  in place. Branch names must not contain AI references.
- Follow existing code style. Comment non-obvious assumptions and public
  contracts; avoid repetitive comments and file inventories.
- Stage named paths only. Get authorization before creating remotes, pushing,
  publishing, sending messages, initializing repositories, making an initial
  commit, or destructive actions. Existing authorization remains valid.
- `origin` is the private archive `bhrugu-setlur/droop-archive`. The public
  `bhrugu-setlur/droop` gets only export commits made as in
  [public repository](docs/development/public-repository.md); never push
  `main`, other branches or history there.
- Never edit files while they produce evidence. Official measurements require
  their specified clean, identified tree; ordinary tests do not.
- Preserve the retained no-follow scratch-directory anchor and exact Docker
  ownership checks. Cleanup must not affect unrelated containers, processes,
  directories, or user files.

## Worktrees and disk space

- Keep only worktrees with a current purpose: `main`, the active development
  branch, unfinished work, and the clean build of a run that is still running
  or not yet archived. Main's STATUS.md lists each remaining feature worktree
  and why it is kept.
- A worktree is stale once its run is archived and sealed, its branch is merged
  or superseded, or it has been idle for two weeks with nothing unique in it.
  Review worktrees after each archived run and at each handoff.
- Before removing a worktree, confirm that no process uses it, it has no
  uncommitted or untracked work, its commits remain on a kept branch, and its
  ignored folders (`scratch/`, `target/`) hold no unarchived evidence. Raw
  simulator output follows the evidence-retention rule below, including its
  removal manifest.
- Remove with `git worktree remove <path>`, never `--force` or `rm -rf`, then
  run `git worktree prune`. Keep branches whose commits identify reviewed builds
  or are cited by evidence; delete a branch only when a kept branch contains it.
- Compiler caches (`target/debug`, `target/release`) in idle worktrees may be
  deleted, but never the executable of a running or unarchived attempt.
- Before launching a measurement, confirm that free disk space exceeds the run's
  storage estimate with margin. A full 7 × 7 calibration needs about 180 GB.

## Checks and review

- Test important behavior and failures. Add regression tests when useful;
  documentation and cosmetic edits do not need new tests.
- During edits, use `tools/check focused <module-or-test>` or relevant integration
  tests. At substantive code handoff, run `tools/check full` once: formatting,
  all standard Rust targets, Python helper tests, and whitespace checks.
- Equivalent Rust checks are `cargo fmt --all --check` and
  `cargo test --all-targets --quiet`; also run `git diff --check`.
  See [development checks](docs/development/checks.md).
- Repeat passing checks only after relevant changes, failures, or a new concern.
  Documentation-only edits need link and whitespace checks, not Cargo tests.
- Use one independent code review when substantive implementation passes checks
  and is ready to merge. Skip extra reviews for routine fixes, documentation,
  cosmetic edits, and ordinary test-only changes. Use an available reviewer;
  verify findings and re-review only affected code when warranted. If none is
  available, report the limitation and deliver the checked work.
- Add security review only for authentication, authorization, payments, secrets,
  cryptography, deserialization, or public network boundaries.
- Experiment contract and evidence review occurs at the explicit measurement
  boundary, separately from ordinary implementation review.

## Project guidance and progress

- Keep durable rules here and check instructions in
  [docs/development/checks.md](docs/development/checks.md). Use
  [docs/README.md](docs/README.md) to find technical references.
- Update STATUS.md once at a meaningful handoff: what changed, checks run,
  remaining blocker, and next action. Keep it short; no per-step logs or review
  transcripts. Preserve existing branch-specific progress.
- Specifications and amendments made on a feature branch do not appear on `main`
  until merged. Main's STATUS.md must name the active development branch and
  latest run; update it whenever either changes. Before relying on `main`'s copy
  of a specification, check that branch's STATUS.md for later amendments.
- Shared rules apply to every branch and worktree. Integrate durable changes into
  `main`; existing branches must incorporate them without losing implementation
  or evidence. Do not restore historical workflow rules or copy unfinished
  feature code into `main` just to propagate guidance.
- [PROJECT_HISTORY.md](PROJECT_HISTORY.md) and old plans are historical reference,
  not required startup reading. No setup script or graph maintenance is needed.

## Measurement boundaries

- Week one's authoritative final-4 result is GO only for the three frozen networks and frozen inputs. Preserve all original reports and fixtures. Never rerun final-4 or reuse any consumed run label/output prefix.
- Fixture C establishes only its frozen static comparison; extraction is shared with PDNSim and only one frozen worst-drop scalar is gated. Do not claim validated silicon stimulus, general accuracy, speed, scale, or signoff from that result.
- Keep calibration and held-out acceptance separate. Freeze the model, inputs, conditions, numerical limits, and run protocol before generating held-out references. Preserve the explicit independent contract check and user approval for the final acceptance run. Save predictions before generating those references; never tune limits to test errors.
- Native readiness/calibration needs its approved inputs, provenance, resource bounds, and actual readiness prerequisites. Do not bypass code-enforced admission or forge approval records. Simplifying an executable admission contract is a separate implementation change.
- The user-authorized [version-2 readiness review amendment](docs/development/readiness-review.md) defines the single independent-review record for the checked readiness route. Preserve legacy approval bytes. Do not impose the experimental R3 multi-model/G/H packaging on routine development; its unfinished entry points remain guarded.
- Do not silently reinterpret hash-bound specifications or approval artifacts to match this policy. If their executable checks require a procedural change, propose the smallest explicit amendment; avoid reopening settled technical decisions.
- State what the measurements support and what remains unvalidated. Keep immutable evidence in `docs/benchmarks/results/`; exclude secrets, local absolute paths, and session UUIDs from portable reports.
- Evidence retention (user decision, September 25, 2026): for every measurement keep the summaries, case/invocation records, decks, streams, reports, reviews and hash indexes. Keep full raw simulator outputs only for the current accepted calibration, any run cited as a live baseline, and week-one evidence. Raw outputs of superseded attempts may be removed because ngspice runs are deterministic and regenerable from the retained decks, pinned inputs and pinned executable; first write a `raw-removal-manifest.json` in that archive listing every removed path, size and SHA-256. Never edit or reseal the retained files.
- Retention amendment (user decision, October 24, 2026): for the future full
  calibration on the uneven grid only, a condition's raw traces may be deleted
  once that condition validates and its compact model row is saved. Keep its
  decks, streams, proofs, raw hashes and records, and list every deleted path,
  size and SHA-256 in the attempt's `raw-removal-manifest.json`. All other
  retention rules are unchanged.
- Retention amendment (user decision, November 21, 2026): for every future run of
  any kind, a condition's raw traces may be deleted once that condition validates
  and its saved result no longer needs them. The October 24 record and manifest
  requirements apply. The manifest must also give each file's `data_sha256`: the
  SHA-256 of its bytes with the `Date:` header line left out. ngspice stamps the
  run time there, so a regenerated trace cannot match the full-file hash. Runs
  finished before this date keep the September 25 rule.
- Raw compression (user decision, November 21, 2026): retained raw traces may be
  compressed in place with macOS file compression (`ditto --hfsCompression`),
  which leaves their contents and SHA-256 unchanged. Check each file's hash
  against its saved record first, replace it by rename only when the compressed
  copy's hash matches, and keep a record of every path, size, SHA-256 and
  `data_sha256`. This does not count as editing a retained file.
- Default tests must not launch ngspice, Docker, or acceptance runs. Use synthetic data and fake processes for software verification.

## Technical references — read only when relevant

- [Five-cell R2 design](docs/superpowers/specs/2026-08-28-cell-current-validation-design.md) and [R4 implementation plan](docs/superpowers/plans/2026-08-28-cell-current-validation.md): five exact SKY130 HD cells, 84 event classes, 336 held-out conditions. Task-scope and numerical requirements remain; the workflow above supersedes repetitive procedural steps.
- Fine-grid amendment (user-directed, September 25, 2026): calibration attempts from 38 onward use a uniform 7 × 7 slew/load grid with activity-quantile interpolation instead of the design's 3 × 3 grid. That is 4,116 calibration conditions (49 per event) and 37,044 simulator calls per full run. The 336 held-out conditions are unchanged. The amendment and later profile amendments are in `docs/development/` (start with `fine-grid-calibration.md`).
- [Frozen week-one contract](docs/superpowers/specs/2026-08-20-gate-contract.md) and [final-4 decision](docs/benchmarks/results/2026-08-27-week-one-gate-final-4-decision.txt): original validation and claim limits.
- OpenROAD runs through `tools/openroad` using Docker. PDNSim requires the platform's `setRC.tcl`; extraction must use the same resistance values. Recheck historical environment versions only when needed.
- Keep v1 resistive–capacitive, CPU-based, and grounded in reference comparisons. No RLC, GPU, ML surrogate, process variation, or two-way thermal expansion without a new scope decision. CPU activity mapping, real grid extraction, UI and thermal work each need their own design before work starts.

## Done

The requested work is complete, relevant checks pass or limitations are clear,
and user work and evidence are preserved. STATUS.md names the next action when
work remains. No extra graph, model-agreement, or status-commit gate is required.
