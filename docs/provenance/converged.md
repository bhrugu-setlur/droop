# Converged shortlist: build the thing with an external truth source

## Converged decision

The shortlist is **1. Droop, 2. TraceWeaver, 3. PQBoot Fault Lab**, with **Proof-Carrying ANN Accelerator** retained only as a conditional fourth branch after Spherra's existing kill test. The ranking favors projects whose result can be disproved by an outside oracle: SPICE and open benchmark grids, formal counterexamples and mutation tests, destructive reset campaigns, or brute-force search plus an independent certificate verifier.

This is deliberately not a ranking of the most futuristic pitches. Rust STA is cut because OpenTimer already provides parallel, incremental timing and CPPR; a Rust rewrite is not a gap. The generic accelerator explorer is cut because Timeloop/Accelergy/SCALE-Sim make UX and new number formats an insufficient moat. Generic hardware fuzzing is crowded. TracePod, HammerMap, and UCIe LinkLab remain partner- or equipment-dependent, and their independent oracle is not currently secured. Fencing CV is dead. Certified quantized inference is downstream of the same bound-tightness question that Spherra has not yet answered.

## 1. Droop — transient power integrity for the open silicon flow

**One-line pitch:** Build a validated transient IR-drop engine for OpenROAD designs, then add a coarse electro-thermal model and an interactive floorplan view that explains when and where supply droop develops.

**Why it wins:** Droop displaces the Rust STA rewrite and accelerator-dataflow explorer. Unlike STA, it occupies a verified open-flow gap: OpenROAD describes PDNSim as a **static** IR analyzer, while the proposed work is time-dependent power integrity ([PDNSim documentation](https://openroad-test.readthedocs.io/en/latest/main/src/psm/README.html)). Unlike the dataflow explorer, its outputs can be checked against SPICE rather than defended as plausible estimates. It also attacks an unresolved part of the existing CPU's tapeout path. The project is not “write a million-node solver” on day one: correctness of PDN extraction, current stimulus, and a small transient solver comes before scale, thermal coupling, GPU work, or ML surrogates.

### Score against the seven criteria

1. **Unique versus existing work:** Yes. It extends the CPU toward physical-design signoff but does not rehash the CPU, Spherra, or prior web products.
2. **Newest technology:** Strong. It plugs into the current open silicon stack; Rust sparse numerics and WebGPU are sensible implementation options. GPU acceleration is earned only after a correct CPU baseline.
3. **Hardware optional:** Yes for v1. Public LEF/DEF, Liberty, and activity traces are enough. A fabricated chip or commercial signoff license is not required.
4. **Real use case:** Directly useful for the 8-bit CPU and for OpenROAD/Tiny Tapeout users who currently have static analysis but weak transient visibility.
5. **Genuinely hard:** Very strong. Modified nodal analysis, sparse transient solves, stable timestepping, parasitic extraction, current-waveform construction, and electrical/thermal validation cannot be outsourced to a generated UI. Bhrugu must understand why the numbers are correct.
6. **Math:** Excellent: sparse linear algebra, RC network dynamics, numerical stability and error, model-order reduction, and the heat equation.
7. **Interactive:** Excellent and native to the problem: scrub time over a floorplan, inspect a droop hotspot, trace its current sources, and compare approximations with the reference waveform.

### V1 scope and pre-committed kill criterion

Budget **10–12 focused weeks**. V1 supports a resistive-capacitive PDN extracted from one OpenROAD design, piecewise current stimuli derived from activity plus characterized cell data, an implicit transient solver, static-limit comparison with PDNSim, SPICE comparison on small subgrids, and a browser heatmap with waveform drill-down. Add a coarse one-way thermal solve only after the electrical path passes. Two-way electro-thermal feedback, inductance, statistical variation, GPU acceleration, and million-node claims are explicitly out of scope.

**Kill gate at the end of week 1:** on two predeclared RC grids and one tiny extracted OpenROAD design, the solver must reproduce ngspice peak droop within **2%** and peak time within **one simulation step**, and its constant-current limit must agree with PDNSim within **2%**. The fixtures, timestep, norm, and compared nodes are frozen on day 1. If any condition fails on day 5, stop this project rather than spending a semester on solver plumbing. A pass proves feasibility, not novelty; V1 still needs an accuracy/runtime comparison on an outside benchmark.

### First week

- **Day 1:** Freeze the mathematical contract and gate: supported RC elements, source model, timestep policy, error metric, two ngspice fixtures, one tiny OpenROAD design, and the exact nodes to compare.
- **Day 2:** Build deterministic MNA stamping and DC solves for the synthetic grids; cross-check the constant-current result with ngspice.
- **Day 3:** Add backward-Euler transient stepping and pulsed-current sources; generate aligned voltage traces and an automated error report.
- **Day 4:** Extract a minimal PDN through OpenDB/DEF and map a synthetic activity pulse onto instances. Compare the DC limit with PDNSim.
- **Day 5:** Run the frozen gate from a clean checkout, publish every mismatch, and make the go/kill decision. Do not start the heatmap until this passes.

## 2. TraceWeaver — trace-mined assertions that must survive formal proof

**One-line pitch:** Mine a small set of temporal properties from passing and failing FST/VCD traces, compile them into SVA/CIRCT, and keep only candidates that survive vacuity checks, formal analysis, and held-out mutation tests.

**Why it is second:** TraceWeaver displaces generic hardware fuzzing, TracePod, and UCIe LinkLab. It has a much shorter route to outside evidence: the known CPU carry-flag mismatch, formal counterexamples, seeded mutations, and outside RTL are available without new lab equipment or a standards partner. CIRCT's LTL dialect is explicitly designed to represent the core formalism beneath SVA, and its Verif dialect includes bounded model checking and counterexample trace support ([LTL](https://circt.llvm.org/docs/Dialects/LTL/), [Verif](https://circt.llvm.org/docs/Dialects/Verif/)). The danger is real: if an LLM names signals and emits obvious `req -> ack` properties, this is an AI wrapper. The trusted core must therefore be deterministic, evaluation-driven, and LLM-free.

### Score against the seven criteria

1. **Unique versus existing work:** Yes, if it is a trace-to-property discovery and triage system rather than another fuzzer or SVA generator. It builds on cocotb credibility without repeating the existing CPU.
2. **Newest technology:** Strong. It uses modern FST/cocotb workflows and CIRCT's active LTL/Verif stack. The novelty claim is the mining/evaluation loop, not the age of the tools.
3. **Hardware optional:** Fully. Simulation and formal backends suffice; FPGA reproduction is optional.
4. **Real use case:** Immediate on the CPU's carry-flag mismatch, then useful to small open-core maintainers who have tests and traces but few durable assertions.
5. **Genuinely hard:** Strong but less defensible than Droop. Reset/phase segmentation, signal-role inference, temporal candidate search, vacuity, assumption management, minimization, and held-out evaluation require judgment. Parts of the mining algorithm are AI-assistable, so the mutation corpus and blinded scoring are essential proof that Bhrugu built more than orchestration.
6. **Math:** Strong: temporal logic, automata, lagged information measures, minimum-description-length ranking, SAT/SMT, and statistical precision/coverage evaluation.
7. **Interactive:** Strong and useful: overlay a property window on the waveform, jump to a minimal formal counterexample, show why a candidate is vacuous, and let the user weaken or reject it.

### V1 scope and pre-committed kill criterion

Budget **8–10 focused weeks**. Restrict V1 to single-clock synthesizable Verilog; VCD/FST plus test outcomes; four property families (stability, implication, bounded response, legal transition); deterministic ranking; SVA or CIRCT LTL emission; one open formal backend; and a minimal waveform/counterexample UI. Evaluate on the 8-bit CPU and two outside small cores with at least 20 held-out seeded mutations. Clock-domain crossing, analog properties, free-form LLM generation, and “supports all SVA” are out.

**Kill gate:** freeze the mutations and labels before tuning. V1 passes only if at least **70% of the top ten candidates per design are non-vacuous and judged useful**, and the accepted assertions improve held-out mutation detection by at least **20 percentage points** over the original tests across all three designs. It must also discover, without a hard-coded carry rule, an assertion whose formal counterexample exposes the CPU carry-flag mismatch. Miss any part and stop or publish a negative result; do not rescue it with a nicer waveform viewer.

### First week

- **Day 1:** Freeze a tiny evaluation set: the carry mismatch, ten seeded mutations on two toy/real designs, held-out traces, and a written definition of “useful” and “non-vacuous.”
- **Day 2:** Parse FST/VCD into clocked epochs with reset segmentation and deterministic signal normalization.
- **Day 3:** Implement only stability and bounded-response mining plus simple MDL-style ranking; no LLM and no UI.
- **Day 4:** Emit SVA or CIRCT LTL, run vacuity checks and bounded formal analysis, and materialize counterexamples.
- **Day 5:** Run the frozen spike. Continue only if a mined, non-hard-coded property exposes the carry issue and the top-ten list is good enough to make the final gate plausible.

## 3. PQBoot Fault Lab — post-quantum boot lifecycle under destructive resets

**One-line pitch:** Use a reviewed ML-DSA implementation inside a measured A/B secure-update state machine, then attack the lifecycle with exhaustive reset boundaries, randomized power cuts, rollback attempts, and—only with proper equipment—physical glitches.

**Why it stays:** PQBoot beats “implement Dilithium on M0+” because the primitive and isolated benchmarks already exist; the unsolved student-sized contribution is the update lifecycle and fault evidence. It also beats HammerMap as the security choice because inexpensive MCU hardware is accessible and the use case maps directly to Generex-class field devices. NIST finalized ML-DSA in FIPS 204 in August 2024, so this is implementation of a current standard, not speculative crypto ([NIST FIPS 204](https://csrc.nist.gov/pubs/fips/204/final)). It ranks below TraceWeaver because existing bootloaders already support PQC and the interactive/math story is weaker. Without destructive tests it is reassembly and should be cut.

### Score against the seven criteria

1. **Unique versus existing work:** Moderately strong. Firmware, tests, and MCU experience transfer, but the cryptographic boot/update lifecycle is new. The primitive alone is not unique.
2. **Newest technology:** Strong: standardized ML-DSA and hybrid classical/PQ signing for long-lived embedded products.
3. **Hardware optional:** No for a credible result. The state machine can begin in simulation, but v1 requires a real board and controlled power interruption. Voltage/clock glitch claims require real lab equipment.
4. **Real use case:** Excellent for long-lived industrial firmware updates, and reusable by embedded teams that need a concrete PQ migration and recovery reference.
5. **Genuinely hard:** Strong when scoped correctly: durable metadata ordering, immutable trust assumptions, rollback counters, key rotation, torn writes, recovery, and physical measurement. Weak if it stops at library integration.
6. **Math:** Moderate: lattice-signature mechanics, resource trade-offs, finite-state safety invariants, and statistical confidence for randomized fault coverage.
7. **Interactive:** Moderate but honest: a host dashboard shows each power cut, recovered state, invariant outcome, and exact durable-write boundary.

### V1 scope and pre-committed kill criterion

Budget **8–10 weeks** on one public development board with a written root-of-trust threat model. Use a reviewed ML-DSA-44 verify implementation; do not implement lattice arithmetic. Build hybrid classical+ML-DSA verification, A/B images, monotonic rollback metadata, key rotation/recovery, a host-controlled power-cut fixture, exhaustive reset injection at every durable-write boundary, resource/energy measurements, and a state-transition dashboard. Physical voltage/clock glitching is a second milestone unless a ChipWhisperer-class setup is already secured.

**Feasibility kill gate at the end of week 1:** the unmodified reviewed verifier must pass official known-answer tests on target while using at most **128 KiB flash**, **64 KiB peak RAM**, and **500 ms per verification**. Freeze the build flags and measurement method on day 1. If it misses any budget, do not disappear into hand-optimizing ML-DSA; drop PQBoot or change the target in a separately justified project. **V1 acceptance** is zero unsigned, stale-version, or unrecoverable boots across every enumerated durable-write reset boundary plus **10,000** seeded randomized power cuts. A software-only campaign does not pass.

### First week

- **Day 1:** Choose the board; write the root-of-trust and attacker model; freeze flash, RAM, latency, and measurement budgets.
- **Day 2:** Integrate the reviewed ML-DSA-44 verifier and official known-answer vectors in a minimal boot-sized harness.
- **Day 3:** Measure code size, stack/heap high-water mark, cycles, wall time, and energy; make the cryptographic feasibility decision.
- **Day 4:** Specify the A/B metadata state machine and its invariants, including every flash write and recovery path.
- **Day 5:** Build the first host-controlled power-cut test at one durable boundary and prove that the result is deterministic and logged. Continue only if the hardware campaign is real, not aspirational.

## Conditional 4. Proof-Carrying ANN Accelerator — only if Spherra earns it

**One-line pitch:** Stream Spherra's deterministic bounds through an FPGA top-*k* engine and return a compact record that a separate Rust verifier can use to reject an incomplete or malformed result.

**Why it is conditional:** This beats a generic ANN accelerator or a general certified-quantization library because it turns Spherra's one rare asset into a hardware/software correctness contract. It is not ranked with the three executable choices because loose bounds kill the value before RTL begins. No result from the current database, recall benchmark, or soak test substitutes for useful prune rate.

### Score against the seven criteria

1. **Unique versus existing work:** Very strong if the certificate is independently checkable; weak if it is merely Spherra on FPGA.
2. **Newest technology:** Strong: proof-carrying approximate retrieval, int4/PQ pipelines, and current hardware IR/formal tooling.
3. **Hardware optional:** No for the final claim, although cycle modeling can precede RTL.
4. **Real use case:** Potentially high for high-assurance retrieval where the implemented scorer defines truth; commercial value is unproven.
5. **Genuinely hard:** Excellent: fixed-point proof preservation, bound scheduling, top-*k*, memory traffic, certificate design, RTL timing, and independent verification.
6. **Math:** Excellent: spherical geometry, interval error, branch-and-bound, fixed-point rounding, order statistics, and cost modeling.
7. **Interactive:** Strong: visualize bound/refine/prune decisions, threshold evolution, epsilon terms, and the exact certificate check.

### V1 scope and pre-committed kill criterion

Do **zero hardware work** until the existing one-week Spherra protocol runs unchanged on 100k SciFact rows at *k*=10 against FP16 brute force. Apply the exact prune-rate threshold already committed in that protocol; the brief records a **5–10%** band, so the experiment record—not this convergence document—must identify the frozen number before execution. Failure kills this entire branch.

If it passes, budget **10–12 weeks** for a cycle model, synthesizable bound/filter/top-*k* pipeline, proof-record format, independent Rust verifier, and FPGA measurements. Add a second gate before RTL: the cycle/memory model must project at least **1.5× end-to-end throughput** over the measured CPU baseline while proof generation plus verification consumes no more than **10%** of end-to-end time. Miss either number and publish the model rather than build hardware.

### First week

- **Day 1:** Freeze dataset, seeds, *k*, FP16 oracle, exact prune threshold, and reproducible run manifest from the already-designed Spherra test.
- **Day 2:** Decompose epsilon and measure empirical tightness/headroom by component.
- **Day 3:** Measure certified prune rate and completeness on the frozen workload; inspect no hand-picked queries.
- **Day 4:** Profile where surviving candidates spend compute and bandwidth; estimate certificate volume without designing RTL.
- **Day 5:** Re-run from a clean environment, publish the full distribution and failures, and apply the pre-committed decision mechanically.

## What we still disagree on

1. **How much TraceWeaver proves Bhrugu is the creator.** Claude's concern stands: trace mining is the most AI-assistable core in the final pool, and polished counterexample explanations could hide a shallow algorithm. Codex thinks reset-aware temporal mining, vacuity handling, formal feedback, and blinded mutation evaluation still constitute a serious original system. We do not resolve this by rhetoric; the 70% precision and 20-point held-out mutation-uplift gate decides it.
2. **Whether Droop is a research contribution or an integration contribution.** Claude is more willing to treat the open-flow gap plus numerical core as sufficient novelty. Codex agrees it is the best project, but not that “transient” alone makes it publishable: published transient solvers exist. The contribution must emerge from a validated current-stimulus model, meaningful speed/scale, explainable error, or upstream OpenROAD usability. Otherwise it is still a strong engineering project, not new EDA research.
3. **How much thermal coupling belongs in v1.** Claude's original pitch coupled transient IR and thermal behavior. Codex would ship validated transient IR first and permit only a coarse one-way thermal layer in v1; two-way coupling before electrical validation multiplies unknowns and weakens the oracle. The shortlist adopts Codex's scope, so this is a remaining ambition disagreement rather than an execution ambiguity.

There is no substantive disagreement about PQBoot: it is third, and it dies without measured fault evidence. There is also no disagreement about the Spherra branch: the existing prune gate has authority, and neither agent gets to move it after seeing the result.

## Recommendation

Run the already-committed Spherra kill test because it is unfinished, not because the accelerator is the default. For a genuinely new start, run **Droop's five-day numerical/oracle gate first**. If it fails, move immediately to TraceWeaver's five-day spike. Choose PQBoot instead only if embedded security is the desired career signal and a physical power-cut campaign can start in week 1. Do not run two builds in parallel; parallel reading is fine, parallel roadmaps are how kill criteria become suggestions.
