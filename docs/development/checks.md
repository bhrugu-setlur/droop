# Development checks

Install Rust 1.97 or newer with Cargo and rustfmt, Python 3, and Git. Run the
commands below from the repository root. No project setup script, Git hooks,
or graph tooling is required.

## During an edit

Choose the library module or test relevant to the change:

```sh
./tools/check focused parse::tests
```

A filter that matches no tests fails. When a change affects integration tests,
run:

```sh
./tools/check integration
```

## Before handing off code

```sh
./tools/check full
```

This runs `cargo fmt --all --check`, `cargo test --all-targets`, Python helper
tests, and `git diff --check`. The wrapper finds Cargo on `PATH` or in
`~/.cargo/bin` and saves full logs under ignored `target/check-logs/`.
Warnings are summarized in the terminal and retained in the logs.

Default tests use saved references, synthetic data, and fake processes. They
do not launch ngspice, Docker, or acceptance runs. Tests marked as ignored stay
ignored; running those requires their own prerequisites and authorization.

About 255 cell-current library tests read private inputs that are not in git:
`.superpowers/sdd/2026-08-28-cell-current-validation` (a link to the private
SKY130 source folder, which must not be published) and the local files
`docs/superpowers/specs/2026-08-30-cell-current-readiness-r3.md` and
`fixtures/cell-current/native-readiness-r3-approval.json`. Without them those
tests return early and count as passed, so a fresh copy passes; `tools/check`
says so at the start and the end. Any one missing path skips them all, even
tests that need only another one. Set `DROOP_REQUIRE_PRIVATE_INPUTS=1`
(any value but empty or `0`) to make a missing input fail those tests
instead. To run them, link or copy the three
paths into the checkout: the link points at the SKY130 folder in the
`cell-current-inputs` checkout (`.superpowers/sdd/2026-08-28-cell-current-validation`),
and copies of the two r3 files are in the `fast-calibration` worktree. Stage
named paths only, so the link and copies are never committed.

For documentation-only changes, check links and run `git diff --check`.
Do not repeat a passing suite unless code changes, failures, or a new concern
justify it. The optional actions in `.codex/environments/environment.toml`
run the same checks and have no startup script.

## Working rules

[AGENTS.md](../../AGENTS.md) is the current workflow. Use a feature worktree
for substantive implementation, preserve unrelated changes, and update
[STATUS.md](../../STATUS.md) at handoff. New worktrees should start from updated
`main`; existing branches should incorporate the shared rules without replacing
their own progress or implementation.

Use one independent review for completed substantive implementation. Routine
fixes, documentation, and ordinary test-only changes do not need an extra review
cycle. Historical plans do not require model consensus or repeated approval of
work already authorized.

Measurements have separate rules. Preserve frozen inputs, numerical limits,
evidence, and required run approvals. The
[readiness review amendment](readiness-review.md) applies to branches containing
the cell-current implementation. Development checks do not authorize experiments.
