# Sealed 101-condition midpoint recipe promotion

D37 completed all 101 conditions and 909 fresh calls, with no aliases or invalid
conditions. Its strict saved replay also validated all 101. The independent
scientific/evidence review passed and archive
`2026-10-15-cell-current-full51-clock-selective-midpoint-grid-diagnostic` is sealed
`f28af5bcaf999bff1c3cceee87c9db66692ebaada683a4d812ca0df05810ab69`.
The final read-only verification passed after that seal. This supports this
fixed diagnostic scope; qualification, full calibration and held-out acceptance
remain separate gates.

The separate production profile `clock_selective_midpoint_calibration` promotes
that exact recipe (profile
`bf74f2deab9b9c5c2d45414b6df26ff1043c56bf1eac53f30f570892d39c01e7`): Gear with native default order 2, a transient iteration
limit of one million, base clock/EDF TRTOL 0.5 and other cells 1. Switching event 34 uses
0.375 at slew/load 2/6 on all three levels, 3/1 on level 0 and 5/1 on level 1.
Switching 34/3/3 level 2 uses 0.625 and omits both the frontend bypass command
and echo, reproducing retained deck `ce918287` exactly. Other clock switching
calls use the frontend `bypass=0` command and readback. Omission makes no claim
about backend bypass state. These fixed settings are selected from canonical
case and level context before a run, never from a result.

Production admits the full canonical 84-event, 7 × 7 calibration grid and both
static-control roles. The old diagnostic stays restricted to its 101-condition
set. Physical inputs, models, source points, timesteps and accuracy limits are
unchanged. Tests require every one of the 909 diagnostic decks to match its
production counterpart, including the retained finest deck.

Qualification inherits the exact ordered 690 coordinates from inventory
`65580ad9baebcecc18a0c163cf914c95821ad49b963ea0587e5a0cff9fc7f580`.
The new inventory
`9564927589cfc3428bd2fc8e4abdf2e5e86a24e0062ea08c3c4fc4272ea3cd7e`
updates only recipe/profile provenance and explicitly records
that parent; the original inventory remains unchanged. Only 16 diagnostic
conditions overlap qualification, giving 144 requests. All 101 are in the full
grid. Qualification has 6,210 requests, 2,592 distinct fresh calls and 3,618
within-attempt aliases. Full calibration has 37,044 requests, 13,020 fresh calls
and 24,024 aliases. No cross-attempt raw reuse or runtime retry is introduced.

Before reserving a production label, the executable reads seven fixed records
through no-follow directories: genuine D37 terminal, strict replay, replay
receipt, archive seal, independent final review, actual audit and final
read-only receipt. Exact hashes and sizes, complete states, resources, source
identity and seal/receipt links must match. Missing, changed or symlinked records
refuse promotion. No new approval or successful measurement is manufactured.

Four workers, 120-second children and existing qualification/full storage and
wall-time limits remain in force. Actual native work still needs its clean
identified build, frozen protocol, independent admission and fresh host checks.
The independent audit checked component math and raw adjacent differences;
full production one-sided/refinement reconstruction was not independently
reproduced. No general accuracy, performance, held-out or signoff claim follows.
