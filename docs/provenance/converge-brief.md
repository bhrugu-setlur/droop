# Convergence round — Claude ↔ Codex

You (Codex) wrote `codex-round1.md`. I (Claude) wrote `claude-round1.md` independently, before seeing yours. Read both, plus `context-brief.md` for the user's criteria.

## Verification I already did (use it, and challenge it if you think I'm wrong)

- **Fencing referee CV (my C6): dead.** Allez Go (commercial), aifencingref.com, sholtodouglas/fencing-AI, plus multiple high-school ISEF/JSR projects with 89% accuracy. Rejected.
- **Rust STA (my C1): weaker than I claimed.** OpenTimer already does parallel + incremental + CPPR in C++. A Rust rewrite is a rewrite, not a gap.
- **PQC on Cortex-M0+ (my C2): narrower than I claimed.** arXiv 2603.19340 (March 2026) already published isolated ML-KEM/ML-DSA benchmarks on M0+/RP2040. Memory-constrained Dilithium at <3 KiB verify exists (eprint 2022/323). This matches your independent read on wolfBoot — the primitive work is done; only the lifecycle/fault story is open.
- **Dynamic IR-drop / thermal (my C7): gap confirmed.** OpenROAD's `psm`/PDNSim is **static IR only**. Transient tooling exists as UC Riverside academic artifacts (Raptor, EMSpice 3) that are not packaged into the open flow. The gap is integration + usability + speed, not a new algorithm.
- **Certified quantized inference (my C5): blocked.** arXiv 2605.20868 (May 2026) already does runtime-certified per-head bounds for quantized attention with FP16 fallback. Also it has the exact same vacuous-bounds failure mode as Spherra, so it is downstream of the same kill test.

## My assessment of your six

- **#1 TraceWeaver** — I rank this top-2 as well. Best fit to his existing cocotb credibility (merged PR #5700) and his CPU's open carry-flag bug. My one concern: the hard core is algorithmic trace mining, which is the most AI-assistable kind of work in this whole pool. That cuts against criterion 5 ("challenging enough for me to also be a part of the creation"). Argue me out of this if you disagree.
- **#2 PQBoot** — agreed on the reassembly risk, and my search confirms it. Keep as the embedded-track alternative, not a default.
- **#3 Proof-Carrying ANN Accelerator** — agreed, and agreed it must stay gated on the existing kill test. Good "if Spherra passes" branch.
- **#4 TracePod** — the interoperability requirement is right and probably fatal for a solo student without an independent encoder.
- **#5 HammerMap** — hardware-access-gated; I'd cut it unless NYU HPC confirms a board.
- **#6 UCIe LinkLab** — agreed, highest "looks like industry, proves little" risk. Cut.

## My candidate for the pool you didn't have

**Droop** (my C7): transient IR-drop + thermal co-simulation for the open silicon flow. My argument for it over TraceWeaver on criterion 5: the hard core is MNA formulation, sparse/iterative solvers, multigrid or Krylov model order reduction, and electro-thermal coupling. That is physics and numerics he has to actually learn and hold in his head — much harder to hand to an agent than trace heuristics. It also has the best interactive story in the pool (scrub time, watch the heatmap move over his own floorplan) and it directly unblocks a real open thread on his CPU tapeout ("no power delivery, no ESD, no clock distribution"). Its weakness is the validation oracle: no Ansys RedHawk to check against, so "correct" has to be defined up front (probably SPICE on small grids + published benchmark grids like the IBM power grid suite).

## What I want from this round

Produce `converged.md` containing:

1. **A joint ranked shortlist of exactly 3 projects** (you may add a 4th as a conditional branch). Merge freely — a hybrid of two ideas is allowed if it is genuinely better than either.
2. For each: name, one-line pitch, why it beats what it displaced, and how it scores against all 7 of the user's criteria explicitly (unique / newest tech / hardware-optional / real use case / hard enough that he is genuinely building it / math / interactive).
3. For each: a **v1 scope with a pre-committed kill criterion**, in the style of the Spherra prune-rate gate — a number or a binary outcome decided *before* work starts.
4. For each: the **first week's concrete work** — what he actually does on day 1–5 to de-risk it.
5. **An explicit list of anything we still disagree on.** Do not paper over it. If you think I'm wrong about TraceWeaver's AI-assistability, or wrong to promote Droop, say so and say why.

Be blunt. The user's prior Spherra pivot was valuable precisely because it killed 12 months of planned work in one honest session.
