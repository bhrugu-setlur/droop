# Flip-flop control timeout recovery

This calibration-only candidate follows the standing user authorization to
recover a complete simulation run under the existing limits. Held-out reference
generation and acceptance remain separately guarded.

Attempt 47 stopped on flip-flop event 37, slew/load 0/0, final control at level 0.
The checked child reached its 120-second limit; all 98 clock-buffer conditions
and the completed grids of the other three combinational cells passed. The
attempt is blocked, its label is consumed, and no candidate library was published.

The timeout reproduced in a separate bounded diagnostic. Quartering voltage
tolerances while retaining CHGTOL 2e-22 did not resolve it. CHGTOL 4e-22 with
the original flip-flop voltage schedule completed all nine requests and passed
controls and adjacent-level curve checks. The earlier curve regression 71/2/6
also passed with the current comparison code. Largest gated adjacent event
metrics were 0.621 and 0.543 microamps respectively, below the unchanged
one-microamp limit. These focused results are not a full calibration pass.

The provisional profile is
`reference-profile-r2-calibration-fine-grid-edf-charge4-fast-provisional.json`,
SHA-256 `9a2324232959101d1a8b58410ff54ad89a7eac74fedcdcd054af01043d383b07`.
Its sole JSON change from the clock-buffer precision fast profile is the exact
cell-policy string ending in `edf_charge4_v7`. It selects CHGTOL 4e-22 C for
every flip-flop condition, control and level before dispatch. Flip-flop voltage
tolerances remain 1e-6 / 5e-7 / 2.5e-7 V. Other cells retain their settings,
including the clock-buffer charge and quarter-voltage recovery, NAND KLU and
multiplexer fixes. Physical inputs, waveforms, timesteps, comparison algorithms,
accuracy and resource limits, pooling and byte-identical-deck reuse are unchanged.
Older profiles retain their behavior; there are no condition-dependent settings
or retries.

The completed 398-condition diagnostic screen rejects this candidate: all
1,530 distinct native calls passed the existing resource bounds, but only 392
conditions validated. Smooth-current accuracy failed at 50/0/5, 52/0/1,
56/0/1, 56/0/2, 56/0/3 and 56/0/5. A canonical quarter-voltage probe repeated
the same six failures. The legacy CHGTOL 2e-22 passes all six in a focused
screen, although it still has the original control timeout. Intermediate
fixed CHGTOL 3e-22, 2.5e-22 and 2.25e-22 also retain curve failures.
No official attempt 48 has started, and no numerical limits were relaxed.
Further recovery uses the explicit [recipe-role amendment](calibration-edf-role.md).

The recovery screen covers
all flip-flop event classes at the fastest slew and every calibration load,
plus earlier flip-flop curve regression points. A software check compares the
screen's rendered control-deck hash sets against every flip-flop control in the
full 7x7 grid. The screen therefore covers every distinct control deck while
remaining a subset of switching-waveform conditions. Retain failed candidates
and report any additional failures. The simulator remains pinned, with four
workers, a 120-second child limit, and existing raw/stream caps.

The explicit charge diagnostic override now applies after fixed cell settings
in test builds. Previously those settings overwrote the requested override,
preventing a valid diagnostic replay. Production builds contain no override
branch. The regression verifies all cells/levels, other precision fields and
thread isolation. Pilot voltage literals generated outside the canonical renderer
were rejected by deck-byte checks and do not count as validated conditions.
Subsequent exports use the Rust renderer directly.

Before any official restart: complete the screen and exact-profile replay without
diagnostic overrides, full software checks, a clean identified release build,
one independent code/contract review and its exact version-2 record, actual
readiness/provenance and resource checks, recorded authorization and a fresh
attempt label. Preserve original evidence and keep the held-out boundary intact.
