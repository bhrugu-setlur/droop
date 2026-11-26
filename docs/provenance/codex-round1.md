# New project directions, ranked

I ranked these by **expected career signal × probability of producing externally credible evidence**, not by novelty alone. The recurring test is: can the result be judged by a formal proof, an interoperability test, measured silicon/FPGA behavior, an upstream maintainer, or an outside user? If the only evidence is a polished demo that you control end to end, it is a weak project no matter how sophisticated the stack looks.

My strongest recommendation is **#1**. **#3 becomes the best hardware project only if Spherra's already-designed kill test passes.** I would not start #5 or #6 without first securing the hardware or external implementation needed for validation.

## 1. TraceWeaver — trace-mined assertions that must survive formal proof

**One-line pitch:** Feed it passing and failing VCD/FST traces; it proposes a small set of temporal hardware properties, compiles them to SVA/CIRCT, and either proves each one or returns the shortest counterexample.

**The genuinely hard core:** This is not “ask an LLM to write assertions.” The difficult work is inferring useful temporal invariants without confusing accidental correlation for design intent. That means reset- and phase-aware trace segmentation, signal-role inference, multi-cycle sequence mining, vacuity detection, clock-domain handling, candidate minimization, and a counterexample-guided loop. A useful assertion must survive bounded/model checking and detect real mutations without rejecting legal behavior. The core evaluation artifact would be a labeled corpus of candidates, counterexamples, and seeded RTL bugs—not screenshots of generated SVA.

**Newest-tech angle:** Build on cocotb 2.x ([2.0.1 was released in November 2025](https://github.com/cocotb/cocotb)) and CIRCT's actively developing SystemVerilog front end plus its [LTL](https://circt.llvm.org/docs/Dialects/LTL/) and [Verif](https://circt.llvm.org/docs/Dialects/Verif/) dialects. CIRCT already represents temporal assertions and bounded model checking; TraceWeaver would supply the missing trace-to-property discovery and triage layer. An LLM may explain signal names or summarize a counterexample, but it is outside the trusted core.

**Math component:** Temporal logic and finite automata; mutual information or transfer entropy for lagged signal relationships; minimum-description-length scoring to prefer small properties; SAT/SMT for proof and counterexamples. There is room for a publishable question: which trace-derived priors most improve mutation score without increasing false assertions?

**Interactive angle:** A waveform view that overlays a candidate property, highlights its antecedent/consequent windows, and jumps from a failed proof to the minimal counterexample. Let the user accept, reject, weaken, or add an assumption, then rerun the proof.

**Real use case + beneficiaries:** Use the 8-bit CPU's carry-flag mismatch as the first real case, then evaluate on two outside cores such as PicoRV32 and a small OpenHW core. You personally get a serious verification tool and a natural route to further cocotb/CIRCT/Yosys contributions. Open-source RTL authors get help converting simulation evidence into regression properties.

**V1 and scope:** **8–10 focused weeks.** Support single-clock synthesizable Verilog, ingest FST/VCD plus cocotb test outcomes, mine four property families (stability, implication, bounded response, and legal transition), emit SVA or CIRCT LTL, run an open formal backend, and show counterexamples in a minimal web UI. Validate against at least 20 seeded mutations across three designs and manually label every proposed property.

**Honest risk:** Assertion generation is already an active research area; projects such as SANGAM combine LLM generation with formal feedback. If TraceWeaver merely produces obvious properties (`req -> eventually ack`) or relies on commercial JasperGold, it is not distinctive. Pre-commit a kill bar: on held-out traces/design mutations, at least 80% of the top-ranked properties should be judged non-vacuous and useful, and the accepted set should catch bugs not caught by the original tests. Without that—or without one outside maintainer using it—this becomes an attractive waveform UI around noisy heuristics.

## 2. PQBoot Fault Lab — post-quantum secure boot tested against power loss and glitches

**One-line pitch:** An open, measurement-driven secure-boot and firmware-update reference for constrained MCUs that uses standardized post-quantum signatures and survives adversarial resets, torn flash writes, rollback attempts, and injected faults.

**The genuinely hard core:** Do not write a new lattice primitive. Use a reviewed implementation, then own the system problems around it: constant-time integration, bounded stack/RAM, immutable root-key handling, A/B image state machines, monotonic rollback counters, key rotation, recovery after every possible interrupted flash operation, and a reproducible fault campaign. The hard result is a precise boot protocol plus evidence that no tested interruption or control-flow fault reaches an unsigned image.

**Newest-tech angle:** NIST finalized [FIPS 203, 204, and 205](https://www.nist.gov/news-events/news/2024/08/announcing-approval-three-federal-information-processing-standards-fips) in 2024; FIPS 204's ML-DSA makes a real post-quantum signing path possible now. The open [pqm4](https://github.com/mupq/pqm4) ecosystem already benchmarks standardized schemes on Cortex-M4, while RP2350 exposes signed boot, OTP, security domains, and fault-injection mitigations in its current [security architecture](https://pip-assets.raspberrypi.com/categories/1260-security/documents/RP-009377-WP-1-Understanding%20RP2350_s%20security%20features.pdf). Those are foundations, not the project itself.

**Math component:** Module-lattice signature mechanics, NTT implementation trade-offs, security-level/size/performance trade-offs, and statistical confidence over randomized fault campaigns. A useful engineering result is a measured Pareto frontier of verify latency, flash, stack, energy, and fault coverage.

**Interactive angle:** A host dashboard drives updates and programmed power cuts/glitches, then renders a state-transition graph showing which boot states were reached, which invariant stopped a bad transition, and where resets occurred.

**Real use case + beneficiaries:** This directly informs how a future Generex-class field device could authenticate long-lived firmware in a post-quantum migration. Embedded developers get a reproducible reference for the part most crypto libraries do not solve: safe lifecycle and failure recovery.

**V1 and scope:** **8–12 weeks**, assuming an RP2350 or roomy STM32 Cortex-M4 target; do not begin on the M0+ unless measurements first show it is viable. Implement classical+ML-DSA dual-signature verification, A/B update and rollback protection, exhaustive reset injection at flash-operation boundaries, cycle/stack/energy benchmarks, and a host test rig. Add real voltage/clock glitching only if a ChipWhisperer or equivalent lab setup is available.

**Honest risk:** wolfBoot and other embedded stacks already support post-quantum algorithms. “I integrated ML-DSA into a bootloader” is therefore a reassembly exercise, not a new project. The differentiation has to be the state-machine proof, interruption exhaustiveness, and physical-fault evidence. If there is no real board, no measured resource envelope, or no fault campaign, this collapses into a crypto-themed firmware demo. Also, never claim side-channel or fault resistance from timing plots alone.

## 3. Proof-Carrying ANN Accelerator — conditional on Spherra's kill test

**One-line pitch:** An FPGA search engine that returns top-*k* results plus a compact, CPU-checkable certificate that every skipped partition was incapable of beating the reported threshold.

**The genuinely hard core:** Map Spherra's deterministic fixed-point scoring and decomposed error bound into a streaming hardware pipeline without weakening the theorem. The design must schedule cell-bound evaluation, int4/PQ refinement, top-*k* maintenance, and DRAM traffic while emitting a small proof record: codec/version parameters, threshold evolution, and the bound used for every pruned cell. A separate Rust verifier must reject any malformed or unsound result. The central research question is whether certified pruning saves more bandwidth and cycles than certificate production consumes.

**Newest-tech angle:** The novelty is not “ANN on FPGA”—that is crowded. It is **proof-carrying approximate retrieval**: an accelerator is allowed to approximate scores internally but its final completeness claim is independently checkable. CIRCT's hardware IR and verification dialects could make the bound/checker pipeline easier to analyze, but plain SystemVerilog is acceptable if it produces clearer timing and formal evidence.

**Math component:** Spherical geometry, interval/error propagation, fixed-point rounding proofs, branch-and-bound, order statistics, and a cost model for prune benefit versus proof and memory overhead.

**Interactive angle:** A search visualizer shows cells being bounded, refined, or pruned; the evolving *k*th threshold; each epsilon component; and the exact certificate checked for the query. This is useful for debugging the theorem, not just presentation.

**Real use case + beneficiaries:** It is the cleanest bridge between your rare Spherra result and the chip-design destination. It could serve high-assurance matching or scientific retrieval where the implemented scorer defines truth and missing a qualifying result is unacceptable. Researchers get a reproducible hardware/software baseline for certified retrieval.

**V1 and scope:** First spend **zero extra weeks** until the existing one-week SciFact/100k-row kill test clears the pre-committed 5–10% prune threshold. If it passes, budget **10–12 weeks** for a cycle-accurate model, synthesizable bound/filter/top-*k* pipeline, Rust verifier, and an FPGA demonstration at 100k–1M vectors. Report LUT/BRAM/DSP use, Fmax, queries/s, energy estimate, prune rate, certificate bytes, and verification time against FP16 brute force.

**Honest risk:** This idea is mathematically excellent and commercially useless if the bounds are loose. Respect the existing kill decision: a failed prune test kills this project too. Even after a pass, random DRAM bandwidth may dominate, a CPU SIMD implementation may be faster, or certificates may erase the savings. Do not revive Raft, storage, or “vector database” scope around it. If the FPGA result is only a simulator running a tiny corpus, it is a portfolio mirage.

## 4. TracePod — an open, standards-based RISC-V execution-trace probe

**One-line pitch:** A low-cost FPGA/MCU probe that captures standardized RISC-V compressed execution trace, detects loss, reconstructs control flow, correlates custom bus/peripheral events, and streams an interactive timeline to a browser.

**The genuinely hard core:** Implementing a decoder is the easy half. The hard system spans the trace ingress contract, clock-domain crossings, high-rate buffering, explicit overflow semantics, packet synchronization after loss, timestamp correlation, program-image/symbol resolution, and deterministic reconstruction across exceptions and privilege changes. The probe must never silently show a plausible but wrong trace.

**Newest-tech angle:** RISC-V's Trace Control Interface reached ratified 1.0 status in late 2024, and the current [Efficient Trace specification](https://docs.riscv.org/reference/e-trace/_attachments/riscv-trace-spec.pdf) was clarified in 2025. The newly consolidated RISC-V library now includes Efficient Trace, N-Trace, unformatted trace encapsulation, connectors, and control interfaces as an interoperable family. This is a better target than inventing another proprietary FPGA logic analyzer.

**Math component:** Entropy/compression analysis, variable-length packet parsing, clock-drift estimation, and proofs or property tests for loss detection and resynchronization bounds.

**Interactive angle:** A Perfetto-like timeline links source, reconstructed instructions, exceptions, and user-defined AXI/interrupt/RS-485 markers. Selecting a gap explains exactly which packet loss or synchronization condition makes the interval unknowable.

**Real use case + beneficiaries:** You get a serious FPGA/firmware/tooling project and a debugger for future RISC-V work. Students and open-core maintainers get a probe they can understand and extend without a commercial trace stack.

**V1 and scope:** **8–12 weeks.** Integrate one open RISC-V core on an FPGA, ingest its trace stream, implement a Rust decoder with golden reference vectors, stream over USB/Ethernet, and render source-correlated control flow. Add one external event channel and fault tests for dropped/corrupted packets. Interoperate with at least one independent encoder or decoder before calling it complete.

**Honest risk:** An open [C-Trace encoder and ecosystem](https://accemic.com/c-trace/) already exists, and commercial probes are far ahead. The only defensible gap is a cheap, reproducible, standards-conformant **probe + correlation + honest-loss UX**, not another encoder. If it only decodes traces produced by a core and testbench you also control, you have proved self-consistency, not interoperability. Pin access and trace bandwidth on affordable boards may also make the physical-probe story infeasible; verify those before writing RTL.

## 5. HammerMap — adaptive DRAM disturbance characterization

**One-line pitch:** An experiment engine that uses active learning to choose RowHammer/RowPress patterns, timing, temperature, and data layouts, mapping vulnerable regions and mitigation behavior with far fewer FPGA-hours than grid search.

**The genuinely hard core:** Build a closed experimental loop over rare, noisy, destructive events. It must reverse-map addresses, execute precisely timed command sequences, control or record environmental variables, distinguish retention errors from disturbance, model censored “no flip yet” trials, reproduce a result, and select the next experiment without overfitting a DIMM. The contribution is the experiment-selection and uncertainty machinery, not a new heatmap on an existing tester.

**Newest-tech angle:** DDR5 is not “fixed.” [Google's 2025 account of the Phoenix work](https://blog.google/security/supporting-rowhammer-research-to/) reports custom patterns bypassing enhanced DDR5 TRR and points to open FPGA platforms; USENIX Security 2025's [Posthammer](https://www.usenix.org/conference/usenixsecurity25/presentation/de-ridder) found refresh-postponed patterns that triggered flips on 86% of 28 tested DDR4 devices. Antmicro's current [open Rowhammer tester](https://antmicro.github.io/rowhammer-tester/) already supports DDR4/DDR5 families, providing a platform to extend rather than rebuild.

**Math component:** Bayesian optimization or contextual bandits, survival analysis for hammer-count-to-first-flip, hierarchical models across banks/DIMMs, information gain, and calibrated confidence intervals. The scientific question is whether adaptive selection finds diverse failure modes faster than strong random and coverage-guided baselines.

**Interactive angle:** Live bank/row vulnerability maps, posterior uncertainty, temperature/timing slices, experiment provenance, and a replay button for any discovered pattern.

**Real use case + beneficiaries:** It fits the NYU HPC security work and teaches memory-controller behavior relevant to CPU/accelerator teams. DRAM-security researchers could reuse an open scheduler and data schema across labs.

**V1 and scope:** **12–16 weeks after hardware access is secured.** Start by contributing to Antmicro's framework, not forking it. On one supported DDR4 platform, implement a reproducible baseline scheduler, adaptive selector, environmental metadata, and analysis UI; compare time-to-first-flip and vulnerability diversity over repeated runs. DDR5 is a second milestone.

**Honest risk:** This is the easiest idea here to underestimate. The supported FPGA boards, DIMMs, thermal control, and long experiments can cost real money and weeks of lab time. Existing platforms already perform attacks and visualization, so a thin Bayesian-optimization layer will not be enough. Do not start unless the NYU lab can provide a supported board and permission. If the adaptive method cannot beat random/coverage-guided search across more than one DIMM, publish the negative result and stop.

## 6. UCIe LinkLab — an executable chiplet-link model with fault injection

**One-line pitch:** A cycle-aware UCIe 3.0 protocol/link-layer model, paired with a small RTL endpoint, that makes retry, CRC, power-state, recalibration, and management failures visible and formally testable without pretending to implement the analog PHY.

**The genuinely hard core:** Translate prose tables and state machines into an executable reference model, define unambiguous ordering/timing semantics, generate adversarial traffic and link faults, and prove safety/liveness properties across retry and power-management transitions. Then differentially test an RTL endpoint against the model. Keeping the model independent enough to serve as an oracle—rather than reproducing the same bug twice—is the central challenge.

**Newest-tech angle:** [UCIe 3.0](https://www.uciexpress.org/webinars) arrived in August 2025 with 48/64 GT/s modes, runtime recalibration, longer sideband reach, early firmware download, and priority sideband traffic. Target the digital protocol/manageability surface that a student can validate; do not claim to reproduce the package channel or high-speed analog PHY.

**Math component:** CRC/error-detection analysis, queueing and flow-control models, temporal-logic liveness, constrained-random coverage, and possibly network calculus for latency/backpressure bounds.

**Interactive angle:** A packet waterfall and animated link-state machine show credits, retries, recalibration, power transitions, injected errors, and the first point at which model and RTL disagree.

**Real use case + beneficiaries:** You learn a current chiplet standard at a much deeper level than a slide deck and produce teaching/verification infrastructure for open chiplet research groups. The architecture, verification plan, and constrained-random environment are directly legible to silicon-interconnect teams.

**V1 and scope:** **10–14 weeks**, but only after confirming access to the necessary specification text. Model one protocol stack and a deliberately small RTL endpoint; build conformance vectors, inject bit loss/reordering/reset events, and prove a bounded set of safety/liveness properties. The acceptance criterion is differential agreement with an independent implementation or vectors—not just model-versus-your-own-RTL.

**Honest risk:** This has the highest “looks like industry, proves little” risk. UCIe's real difficulty includes analog/package behavior you cannot reproduce on a Basys3, and specification access/licensing may constrain an open implementation. Without independent vectors, a university partner, or another endpoint, the model has no trustworthy oracle. If that validation partner is not secured in the first two weeks, drop it rather than spend a semester animating a self-consistent state machine.

## What I would actually do

1. **Run Spherra's one-week kill test exactly as already committed.** It is an option-value experiment, not a new roadmap.
2. In parallel only at the reading/prototype level, spend **3–4 days** on a TraceWeaver spike: parse one real FST, infer only bounded-response properties, emit formal checks, and see whether the CPU carry-flag bug yields a useful counterexample.
3. If Spherra clears the prune gate, choose between **#1 and #3** based on the desired signal: #1 maximizes OSS adoption and verification-tool depth; #3 maximizes hardware/math differentiation. Do not try to build both at once.
4. If Spherra fails, choose **#1**. Choose **#2** instead only if you want embedded-security depth and can obtain a fault-injection setup. Treat #4–#6 as partner/equipment-dependent opportunities, not default plans.

The most important filter is external truth. For #1 it is formal counterexamples and mutation score; #2, physical reset/fault campaigns; #3, certified prune rate and measured throughput; #4, independent interoperability; #5, replicated DIMM results; #6, independent conformance. That is what keeps an AI-assisted project from looking like orchestration.
