# Context brief — new project ideation for Bhrugu Setlur

## Who

NYU ECE undergrad (3.74 GPA), rising 4th year. Long-term goal: **chip design at Apple Silicon / Nvidia / Broadcom / Qualcomm**. Hardware is the destination; software work is a means. Currently: embedded firmware contractor (Generex, STM32/ARM Cortex-M0+), SRE-automation MCP intern (Tokonoma.ai), NYU HPC pen-testing VIP.

Languages: C, C++, C#, Java, Python, **Rust**, JS/TS.
Hardware: Verilog, FPGA (Basys3), Vivado, iverilog, STM32, Arduino, RS-485, ToF sensors, circuit design, soldering.
Frameworks: React/Next.js, Supabase, Postgres/pgvector, Docker, K8s, Helm, MCP, Quickwit, OpenTelemetry, GCP, Vercel.
First merged OSS contribution: cocotb PR #5700 (Python HDL verification). Wants more merged OSS.

Works with Claude Code + Codex as co-developers, with a heavy spec-driven / TDD / independent-review workflow (superpowers skills, graphify knowledge graphs, chronicle session logs).

## Everything already built (do NOT propose a rehash of these)

1. **Spherra** (Rust, in progress, NOT abandoned) — distributed vector DB for 768-dim RAG embeddings. PolarLSM (durable writes/segments/compaction) + PolarRouter (spherical direction cells, certified pruning). TurboQuant-inspired codec: randomized orthogonal (Hadamard) conditioning, int4 SoA quantization, PQ96x8 residual refinement, **deterministic fixed-point scoring with exhaustive per-score error certificates** proven sound over a 2,000,000-trial soak with zero violations. 756k+ fuzz runs. recall@10 = 0.9775 on BEIR SciFact.
   **Strategic state (2026-08-07, decided jointly with Codex):** M2 Raft/consensus roadmap STOPPED. Qdrant shipped TurboQuant compression 3 months ago; a 14.7k-star Rust impl exists. The DB is table stakes; the *certified error bounds* are the only rare asset. A one-week kill-test is designed: decompose epsilon, measure empirical tightness headroom, measure prune rate at k=10 on 100k SciFact rows against FP16 brute force, pre-committed kill threshold 5–10%. Succeed → certified completeness is the product (library / paper / specialized verifier / possible accelerator). Fail → publish library + write-up and close.
   Codex previously ranked a **biometric 1:N fingerprint/face verifier** as the sharpest wedge for certified search (the scorer defines truth, so certification doesn't compete with embedding quality), but procurement/regulatory access is hard.
   M1 open: segment format not frozen, codec params provisional, R7 quality gate failed on corpus scale (61 GB oracle vs 20 GB cap).

2. **8-bit CPU, RTL to GDS** (Verilog + C++) — ALU, register file, control unit, Harvard memory, L1/L2 cache hierarchy, virtual memory (4-entry TLB + cache-mediated MMU), two-pass C++ assembler. Hardware-verified on Digilent Basys3. Core ~1.094 mm². Open: tapeout path (chipIgnite ~$15k / Tiny Tapeout / academic MPW), padframe/ESD/power/clock distribution, ASIC-safe boot, carry-flag spec mismatch, CI.

3. **Tokonoma MCP** (Python, internship) — SRE-automation MCP server; vector-proximity memory dedup with eval-driven threshold tuning, embedding-gated recall, runbook ranker boosts, presigned-URL attachments, observability hardening.

4. **Generex firmware** (C, contract) — STM32 Cortex-M0+ industrial battery-monitoring sensor; 4 laser ToF sensors, RS-485 protocol, hardware-independent portable C, 354 automated checks off-device, hysteresis debouncing + time-based confidence model to reject false alarms.

5. **Growcery** (TS/Next.js/Supabase) — pickup marketplace for local gardeners; Stripe Connect + Apple Pay, Mapbox, deployed on Vercel. Done May 2026.

6. **Grouply** (React/Next/TS) — merges multiple Google Calendars into a shared group view, availability-ranking algorithm, Gemini scheduling assistant. Done Dec 2025.

7. **LineLab** (FastAPI + React + XGBoost) — NYC transit sandbox with ML models. 3rd place Code4City hackathon.

8. **Spotify sorting** (TS/Next.js/Postgres) — OAuth PKCE + idempotent playlist-sorting pipeline. Foundation merged; sorting pipeline designed but not implemented.

9. **Automatic card shuffler/dealer** (Arduino/C++, servos, steppers, LCD, light sensors, laser-cut + 3D-printed).

10. **Personal tooling** — `graphify` (any input → knowledge graph, deterministic AST index + semantic extraction), `chroniclekit` (auto session-history vault with recall CLI), `gardenkit` (personal knowledge vault + gardener agent), portfolio site with a chip-layout canvas animation.

## The ask

Propose **new project ideas**. Criteria, in the user's words:

1. Must be unique versus everything above.
2. Should incorporate some of the newest technologies.
3. Need NOT be chip/hardware specific, though hardware-adjacent ideas are welcome.
4. Must have a real use case for him, and ideally other people if open-sourced.
5. Must be challenging enough that he is genuinely part of the creation (not just orchestrating agents).
6. Optional but nice: a **math** component.
7. Optional but nice: an **interactive** feature.

Additional framing: he builds with Claude + Codex as pair agents, so the project should be big/hard enough to still be impressive despite AI assistance. Spherra is explicitly NOT ruled out — ideas that build on it or its tech stack are acceptable but not required.

## Deliverable for this round

Produce **5–7 independent project ideas**, each with:
- One-line pitch
- The genuinely hard technical core (what makes it non-trivial even with AI assistance)
- Newest-tech angle
- Math component (if any)
- Interactive angle (if any)
- Real use case + who else benefits
- Rough scope: what a v1 is, and what it would take in weeks
- Honest risk: what would make this fail or turn out to be a portfolio-project mirage (be as blunt as the Spherra pivot analysis was)

Be opinionated and rank them. Avoid generic "build an LLM wrapper" ideas. Do not propose anything that is a thin re-skin of what he already built.
