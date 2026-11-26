# Evidence logs restored (November 25, 2026)

The CPU droop archives from step 5 to step 8 list their ngspice and Droop solve logs in their
`sha256.json`, but `.gitignore`'s `*.log` kept every one of them out of git. The council's code
review of the wrap-up branch found this. Since then logs under `docs/benchmarks/results/` are no
longer ignored, and `.gitattributes` keeps their bytes exact (no line-ending or whitespace changes).

436 indexed logs were missing from git. 431 were found unchanged (the same SHA-256 as their
index) in their run folders under `target/` of the `cell-current-inputs` checkout, and were added
to their archives as they were (commit `a67819f25`). No index or other archive file was edited.

The other five, all from the diagnostic runs (not the frozen run) of
[step 6's redo, block-8](../benchmarks/results/2026-11-14-cpu-droop-step6-block-8/result.md), were
found on November 26 in the `cpu-droop` worktree's copy of that archive, also unchanged, and were
added the same way:

- `diagnostics/fall/L0/run.log`
- `diagnostics/fall/L1/run.log`
- `diagnostics/fall-itl/L1/run.log`
- `diagnostics/rise/L0/run.log`
- `diagnostics/rise/L1/run.log`

Every CPU droop archive (step 5 onward) now holds every file its index lists, each matching its
hash. The September five-cell archives are different on purpose: their indexes also list raw
simulator traces that were kept out of git when `main` was built from the trace-free history.
