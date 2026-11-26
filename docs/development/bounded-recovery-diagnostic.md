# Calibration-49 bounded recovery diagnostic amendment

On October 9, 2026, the user explicitly answered "i approve" to the independently
reviewed diagnostic amendment. Approval covers implementation, software checks,
actual independent admission and the fixed three-arm diagnostic below. It grants
no replacement qualification, full calibration or held-out reference authority.
Original profiles, approvals, failed evidence and numerical gates retain their
bytes and meaning.

The exact reviewed [proposal](../../fixtures/cell-current/bounded-recovery-approved-proposal.json)
(SHA-256 `7f9c949ce0e2140048c48a9c9466f7d77a198b8b1a31799fc890f5694844fd38`)
and [deck matrix](../../fixtures/cell-current/bounded-recovery-deck-matrix.json)
(SHA-256 `cfe2085c1c4d66f2b84ae244995a4ee74b775f4eb865bcab86c3b204c2de0efd`)
are retained unchanged as the original proposal bytes. Their proposed-status
wording is historical; this amendment records the subsequent explicit approval.
The actual independent proposal review is retained in the calibration-49
supervisor handoff. The earlier [EDF precision amendment](long-preparation-precision.md)
is amended only for this diagnostic; all its other settings and scopes remain.

## Closed inputs and settings

Run these arms in order, each under its own new, unused label and output prefix:

| Arm | Exact profile SHA-256 | Simulator changes |
| --- | --- | --- |
| baseline | `986ddccae5358319ef7968cbc2d8f6f49a04926c5e8950ae0e0833f22d10e1d7` | None; all decks match approved calibration 49 |
| voltage-half | `cb5aebc4a4a47b0a3a5731ff12a335d96228696370d58f7c6779f8bcce8f458c` | Halve MUX and clock-buffer VNTOL in every role/level |
| voltage-half-clock-iterations1000 | `a9412aa45df89084a9717bab5722aadde185a681ec5e38c55fe43ac057987133` | Same VNTOL; clock-buffer ITL4 1,000,000 to 1,000 |

Each profile appends only its closed `bounded_recovery_arm` marker to the
approved `6707dedb` profile. That marker binds the fixed diagnostic policy and
never becomes a runtime override. Profile identities remain distinct in every
proof and review. Baseline decks are byte-identical to calibration 49. The two
other arms may differ only in the predeclared VNTOL and clock-buffer ITL4 tokens.
MUX charge floor remains 8e-22 C, clock-buffer charge floor remains 4e-20 C;
MUX ITL4 remains 1,000,000. No physical stimulus, numerical gate, other option,
timestep, solver, Gear integration, 19 ns origin or 10 ns guard changes.

Exact ordered coordinates: (28,3,0), (34,1,1), (34,2,1), (34,2,2).
Each has switching, initial control and final control at levels 0,1,2:
36 requests, 30 distinct decks and six within-arm identical-deck aliases.
Every rendered request must match the frozen matrix before a label is consumed.
No prior-run or cross-arm reuse, subset, override, resume or automatic retry.
Expected baseline failure/cancellation is retained; the next predeclared arm
may run after bounded cleanup and terminal handling. Unexpected identity,
ownership or admission failure stops the sequence until investigated.

## Resources, admission and evidence

The dedicated `cell_current diagnose-bounded-recovery` route admits only these
profiles, the fixed four conditions and original manifest `f318ee26`. It cannot
publish a qualification terminal or model; full calibration, qualification,
precision-probe and held-out routes refuse its diagnostic identities.

Per arm: four workers; 120 seconds of sleep-inclusive wall time per child;
1,800 seconds per arm; 32 MiB raw; one million samples; one MiB per stream,
case and terminal; four GiB aggregate storage; at most 36 admitted requests.
Free disk bytes must exceed 30 times 32 MiB plus 32 GiB = 35,366,371,328.
Maximum simulator time across all arms is 90 minutes; 20–45 minutes is an
estimate excluding implementation, checks and admission preparation.

Before launch, require focused/full software checks, one actual independent
code/measurement review, a clean identified executable, version-2 review binding
for each exact profile, READY-6, pinned source/tool identities, a fresh issue
snapshot, unused labels/prefixes, disk space, AC power and open lid. Do not
manufacture review assertions or alter the original recipe/approval bytes.
Exporters never launch ngspice; default tests use synthetic processes/data.

Retain both successful and failed native evidence and actual scientific
terminals. CLI exit zero alone is not a pass. Keep the agent session active
through the sequence and handle each terminal immediately. Passing an arm
requires all four conditions, 36 returns, 30 launches, six valid aliases and
every original numerical/resource check. Review/archive outcomes before choosing
any candidate. Later qualification and full calibration need separately frozen
protocols and applicable authorization; the suggested 1,818-condition union is
not authorized by this diagnostic approval.

## Simple Explanation

Test four known failure conditions with three fixed simulator settings before
spending another night on a full run. Preserve failures and keep all pass/fail
limits fixed. This approval allows the small diagnostic only.
