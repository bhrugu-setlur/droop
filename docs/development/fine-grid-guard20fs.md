# Fine-grid calibration: uniform 20 fs corner spacing

The user approved preparing this candidate after the successful wider screen on
September 27, 2026. Fixture:
`fixtures/cell-current/reference-profile-r2-calibration-fine-grid-guard20fs-provisional.json`.
SHA-256: `c880dfea57d11dc56636e187ca13cdf0de56db0313b5a3b2f9a7471e43109237`.
Manifest unchanged: `f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd`.

Only `breakpoint_guard_s` changes from 1e-14 to 2e-14 in the exact previous
10 fs profile. Auxiliary source knots are placed 20 fs around each input corner,
with voltages interpolated from the same waveform. Original transition times,
levels, ITL4=1000, CHGTOL=5e-22 C, timesteps, Gear integration, controls, comparison
rules and numerical/resource limits remain unchanged. Older exact profiles retain
their original spacing. There are no adaptive retries or per-condition settings.

## Evidence and limits

Attempt 40 was BLOCKED at event 5 / slew 4 / load 1 / level 2. Two isolated
reproductions matched its partial numerical array exactly. Alternative spacing
and smaller timesteps allowed that isolated deck to finish. Spacing sensitivity
was non-monotonic; the simulator's internal failure cause remains uninstrumented.
These isolated completions did not themselves validate a replacement profile.

A frozen uniform-20-fs screen then validated **48/48 complete conditions and
432/432 simulations** in 931.464 awake seconds. It covered all 40 new event-5
NAND grid coordinates and eight difficult other-event points, including all three
historical failure coordinates. Production control and refinement checks passed
with an explicit test-only spacing override. Of 96 event refinement comparisons,
90 used raw full-window checks and six used the existing one-sided discontinuity
and feature-alignment rules. Do not describe all comparisons as raw-window passes:
original differences reached 29.730481 µA at 5/0/1 before the existing checks;
the smooth-region difference there was 0.039450 µA. At 55/1/5 the original
1.022790 µA difference became 0.762471 µA in the existing smooth-region comparison.
No limit was loosened.

Evidence is sealed in the original checkout's
`docs/benchmarks/results/2026-09-27-cell-current-attempt40-diagnosis/` and
`docs/benchmarks/results/2026-09-27-cell-current-guard20fs-screen/`.
The screen excludes the nine shared legacy event-5 coordinates and most of the
full inventory. It establishes neither full-grid convergence nor held-out/model
accuracy. The official full run remains separately gated.

## Production binding and measurement boundary

The regression compares all 37,044 production decks byte for byte with the
screened renderer, including unchanged non-source lines and inherited settings.
It rejects modified profile bytes, unrecognized spacing and stale review bindings;
older profiles retain their previous decks. Before launch, all 48 saved screen
conditions must pass under this exact production profile with no diagnostic
overrides, requiring no new simulator calls.
All 48 saved conditions subsequently passed this production replay with every
diagnostic override absent; results matched the screen exactly apart from its
override metadata. The operator handoff retains the replay and verification.

Complete full software checks, create a fresh clean build with its own target,
and obtain one independent exact-build review and version-2 review record. Repeat
input/tool/build/storage/provenance and archive-copy preflights before the separately
approved full calibration. Use a new label; never resume failed attempts or reseal
evidence. Retention follows AGENTS.md, including protection of attempts 32 and 37.
Held-out acceptance requires its separate frozen-contract review and approval.

The planning estimate remains about 82 awake hours and 283 GB of output for
4,116 conditions / 37,044 calls. Keep two workers, a 120-second child timeout,
1,111,320-second aggregate ceiling, 768 GiB logical storage ceiling and physical
launch threshold of 433,519,291,434 bytes. Never lower limits to pass preflight.

## Simple Explanation

The 20 fs setting passed a wider selected test. This exact profile lets us assess
it in a reviewed full run; success across the entire grid remains unproven.
