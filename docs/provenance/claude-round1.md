# Claude independent ideas — round 1 (written before seeing Codex)

## C1. Rust incremental static timing analyzer + interactive critical-path explorer

**Pitch:** A parallel, incremental STA engine in Rust with Python bindings and a WASM critical-path/slack explorer — the tool his own CPU tapeout needs and open EDA lacks.

**Hard core:** Liberty/SDF/SPEF parsing, NLDM delay interpolation, RC interconnect reduction, clock-network and CPPR handling, incremental re-timing on netlist edits, graph longest-path over millions of arcs with correct min/max and multi-corner. None of this is AI-generatable without understanding the timing model.

**Newest tech:** Rust + rayon, WASM/WebGPU front end, incremental dataflow.
**Math:** Longest-path on DAGs, piecewise-linear interpolation, statistical timing (max of correlated Gaussians, moment matching), CPPR credit computation.
**Interactive:** Browser slack histogram → path drill-down → per-arc delay attribution.
**Use case:** Directly on his CPU tapeout path; open EDA (OpenROAD ecosystem) is bottlenecked on OpenSTA's speed and scriptability.
**Risk:** OpenSTA is mature and correct; "faster" is only interesting if he validates parity on real designs. Massive surface area — could stall at Liberty parsing forever. Needs hard scoping to a single corner + single mode for v1.

## C2. PQC on the smallest silicon: ML-DSA / ML-KEM for Cortex-M0+ with verified secure boot

**Pitch:** A RAM-streaming, constant-time ML-DSA (Dilithium) + ML-KEM implementation for ARMv6-M (Cortex-M0+) plus a signed-firmware-update reference — the class of chip his day job actually ships.

**Hard core:** M0+ has no DSP, no barrel-shifter tricks of M4, ~8–32 KB RAM vs Dilithium's ~50+ KB working set. Requires streaming NTT, on-the-fly matrix expansion from seed, careful Montgomery/Plantard reduction on a 3-cycle multiplier, and constant-time proof. pqm4 (the canonical benchmark suite) targets Cortex-M4; M0/M0+ coverage is thin.
**Newest tech:** FIPS 203/204 (finalized Aug 2024), NIST IR 8547 transition timelines, Plantard arithmetic.
**Math:** Cyclotomic ring arithmetic, NTT over Z_q, modular reduction proofs, rejection sampling bounds.
**Interactive:** Weak — a cycle/RAM profile dashboard at best.
**Use case:** Generex firmware needs authenticated updates; the whole embedded industry has a PQC migration mandate and no good ARMv6-M story. OSS: a pqm4-style repo for M0+ would get real users.
**Risk:** May be genuinely impossible to fit stock Dilithium in the RAM budget — must scope to ML-DSA-44 verify-only first (verification is the actually-needed operation for secure boot and is far cheaper). Benchmarks-only projects read thin without the secure-boot product around them.

## C3. Accelerator dataflow explorer (interactive systolic-array / NPU performance model)

**Pitch:** An interactive cycle-approximate model of matmul accelerators: choose dataflow (weight/output/row stationary), tiling, and number format (INT4/FP8/MXFP4), see latency, DRAM traffic, and energy live.

**Hard core:** Analytical + cycle-approximate modeling validated against real hardware; tiling search as an integer program; energy modeling per memory level.
**Newest tech:** Microscaling formats (MXFP4/NVFP4), sparsity, attention-specific dataflows.
**Math:** Polyhedral/loop-nest analysis, ILP or constraint search over tile sizes, roofline analysis.
**Interactive:** Very strong — this idea *is* a visualization.
**Use case:** He learns accelerator design (exactly the Apple/Nvidia interview surface); students get a tool.
**Risk:** Timeloop/Accelergy/SCALE-Sim already exist from MIT/ARM. Differentiation is UX and modern formats, which is a weaker moat. Validation against real silicon he doesn't have is the hard part; without it, the numbers are fiction.

## C4. Hardware fuzzing that people can actually run

**Pitch:** A cocotb-native, coverage-guided differential fuzzer for RISC-V cores — DifuzzRTL's idea packaged so a non-researcher can find real bugs in CVA6/Rocket/BOOM in an afternoon.

**Hard core:** RTL coverage instrumentation (Verilator toggle/FSM coverage → fuzzer feedback), constrained-random instruction generation that stays architecturally legal, differential comparison against Spike, minimizing failing traces.
**Newest tech:** Verilator 5, cocotb/pyuvm, modern coverage-guided fuzzing.
**Math:** Weak — coverage/entropy heuristics at best.
**Interactive:** Coverage dashboards, trace diffs.
**Use case:** Directly serves his stated OSS goal — filed hardware bugs in real cores are extremely credible for chip-design hiring, and he already has a merged cocotb PR.
**Risk:** Academically crowded (DifuzzRTL, ProcessorFuzz, TheHuzz, plus 2025–26 leakage-contract fuzzing). The genuine gap is usability, not novelty — which is real value but reads as "engineering polish," not invention. Also: bug yield is luck-dependent.

## C5. Certified numerics for quantized inference (Spherra's asset, generalized)

**Pitch:** Turn Spherra's proven per-score error certificates into a general library: sound, deterministic bounds on how far a quantized model's output can be from FP32, computed at runtime.

**Hard core:** Sound error propagation through nonlinearities and softmax without the bounds going vacuous; making it fast enough to be free.
**Newest tech:** INT4/MXFP4 quantized inference, MLX/Apple silicon.
**Math:** Strongest of any idea — interval arithmetic, concentration inequalities, randomized-rounding analysis.
**Interactive:** Per-layer error-budget visualization.
**Use case:** Real question nobody answers ("how wrong can this quantization be on THIS input").
**Risk (severe, and it is the Spherra failure mode again):** arXiv 2605.20868 (May 2026) already does runtime-certified bounds for quantized attention with FP16 fallback. And the bounds may be vacuous — which is exactly the open kill-test on Spherra. Do not start this before Spherra's own prune-rate experiment answers whether his bounds are tight in practice.

## C6. Fencing right-of-way referee (CV + audio + scoring-box signal)

**Pitch:** Pose + blade-audio + actual scoring-box electrical timing fused into a right-of-way call with a video-review UI.
**Assessment: reject.** Allez Go (commercial), aifencingref.com, sholtodouglas/fencing-AI, and multiple high-school ISEF/JSR projects already occupy this. The scoring-box hardware integration is the only novel part and it is small. Reads as a hobby project next to a tapeout.

## C7. Open-source dynamic IR-drop + thermal co-simulator for the OpenROAD flow

**Pitch:** Transient power-grid and thermal analysis for open silicon — the analysis his own tapeout needs and OpenROAD does not have.

**Hard core:** Extract the PDN as a giant RC(L) network from LEF/DEF, build per-instance switching current waveforms from gate-level activity, then solve a million-node transient system fast. Requires sparse direct/iterative solvers, multigrid or Krylov subspace methods, model order reduction, and thermal coupling (Joule heating changes resistance, temperature changes leakage).
**Newest tech:** Rust + sparse solvers, GPU/WebGPU acceleration, optional ML surrogate for fast screening (this is where the current papers are).
**Math:** Strongest hardware-side idea — MNA formulation, sparse LU/Cholesky, preconditioned conjugate gradient, algebraic multigrid, Krylov model order reduction, and the heat equation coupled to the electrical solve.
**Interactive:** Excellent and natural — scrub time, watch the IR-drop and temperature heatmap move across the actual floorplan.
**Use case:** His CPU tapeout has an explicit open thread: "no power delivery, no ESD, no clock distribution." Open-silicon (Tiny Tapeout / chipIgnite / OpenROAD) users have static IR only.
**Verified gap:** OpenROAD's `psm`/PDNSim is **static IR only**. Transient tools exist as UC Riverside academic artifacts (Raptor, EMSpice 3) but are not part of the open flow and are not packaged for use. The gap is real; the novelty is integration + speed + usability, not the algorithm.
**Risk:** Accuracy validation is hard without a commercial golden reference (Ansys RedHawk) — he must define what "correct" means up front, probably SPICE on small grids. Also risks becoming a solver-plumbing project if the activity/current-waveform modeling is hand-waved.

---

## My ranking before convergence

1. **C1 (Rust STA)** — biggest real gap, directly serves his tapeout, high math, high interactivity, hardware-career-aligned. Scope risk is the thing to manage.
2. **C2 (PQC on M0+)** — sharpest real-world need, real users, genuinely hard constraint satisfaction, ties his job to his career.
3. **C4 (hardware fuzzing, usable)** — best OSS-credibility-per-week, weakest on math/novelty.
4. **C3 (dataflow explorer)** — best interactivity, weakest moat.
5. **C5 (certified quantization)** — best math, worst timing; blocked behind Spherra's own kill test.
6. **C6** — reject.
