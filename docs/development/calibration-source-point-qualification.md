# Source-point qualification amendment

The user instructed “ok go” after the two passing recovery diagnostics were
completed, independently reviewed and sealed, and broader qualification was
identified as the next step. Proceed with this qualification and its routine
preparation without another start-step approval. Held-out acceptance remains
separate.

Select the first complete passing arm, `mux-charge-half-clock-62p5fs`. It uses
less change to MUX charge precision than the second arm and its largest applied
current comparison in the four-condition diagnostic was 0.891299 microamps
against the unchanged 1 microamp gate. This selection is not a claim that it
works over the remaining grid.

## Exact promotion and inventory

The promoted profile changes only the namespace marker from
`source_point_recovery_arm` to `source_point_calibration_arm`; all other JSON
values and generated decks are identical to the first passing diagnostic.
Diagnostic profiles retain their four-condition scope and stay forbidden on
qualification/full-calibration routes. Production promotion requires a new
actual implementation review and clean identified build; old review identities
cannot admit it.

Profile SHA-256: `9d7a3625d155309b08d8a3df77637a53c41bdb6677e047bb46604c9388e26507`.
Inventory SHA-256: `2cb2062f57238f3d5b0ea7509705fd6eddd13b463e6e83c1342614fe7e051ff0`.
Passing diagnostic index: `80fabdbb49c65b3d00cd5473a8bc98ea3af3bf1dfa22af3f68e989417cb2ebe9`.

Qualification is the exact ordered union of the original 686 conditions and
28/3/0, 34/1/1, 34/2/1, 34/2/2: 690 conditions and 6,210 requests. Every
condition needs switching, initial control and final control at all three
levels. The original 686-case inventory and its executable route are unchanged.
No adaptive settings, retries, subsets, resumption, prior/cross-attempt reuse,
or runtime overrides. Identical decks may be reused only within this attempt,
with exact origin provenance.

MUX CHGTOL is 4e-22 C in every role and level, with original MUX VNTOL. CLK
redundant source spacing is 62.5 fs, with half VNTOL and CHGTOL 4e-20 C.
EDF switching CHGTOL remains 1e-20 C. ITL4 remains 1,000,000. All other cell
policies, physical corners/endpoints, stimulus, Gear/timestep levels, 19 ns
origin, 10 ns preparation, current representation and numerical gates remain
fixed. Freeze all exported deck identities before the native launch.

## Measurement admission and bounds

Use four workers, 120-second sleep-inclusive child timeout, six-hour
sleep-inclusive whole-attempt timeout, 32 MiB raw, one million samples, 1 MiB
streams/case report, 8 MiB terminal and 256 GiB aggregate attempt cap. The only
inventory-scaled changes are maximum requests 6,210 and case-report storage
credit 690 MiB. Required free disk is the frozen distinct-deck count times
32 MiB plus 32 GiB margin. Require fresh AC/open-lid, source/tool/readiness,
clean-build/version-2-review, unused label/prefix and upstream issue checks.

Independently verify the implementation and final frozen measurement contract.
Keep active supervision through the scientific terminal; preserve real failures
and interpret the outcome immediately. Retain all raw/decks/proofs/streams,
case/invocation records, original directory inventories, timings, reviews and
indexes. Replay saved data without native calls or overrides, independently
verify evidence and seal the archive.

A passing qualification validates only these 690 conditions. A subsequent full
4,116-condition calibration needs its own frozen protocol, space preparation
and admission. This qualification generates no candidate model or held-out
reference. The current accepted calibration and saved predictions remain
preserved.

## Simple Explanation

Use the first setting that passed the small tests, then repeat the larger test
with all four previously missed problem cases included. Keep every pass/fail
limit fixed and record what actually happens.
