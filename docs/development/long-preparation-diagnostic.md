<!-- Purpose: Freezes the authorized calibration-only longer-settling diagnostic and its admission boundary. -->

# Longer preparation diagnostic

The user authorized implementing and running the fixed 24-case proposal on
October 7, 2026 ("ok go"), following the calibration-only
[preparation-tail diagnosis](interpolation-preparation-tail.md). This is a
separate diagnostic, not a full calibration, candidate model or held-out run.
The retained proposal in the supervisor's sealed
`2026-10-07-cell-current-interpolation-diagnosis` archive has SHA-256
`0c88695895aa9e2e1218ce03a84959fc0ead8e57c3a136a1aef474d07ad684cf`.

## Fixed inputs and timing

The diagnostic uses the original fine-grid manifest, SHA-256
`f318ee263ce8940f2e7a114266068a347c0ae33156f2ed64fff08346117adadd`.
Its [separate profile](../../fixtures/cell-current/reference-profile-r2-calibration-long-preparation-diagnostic.json)
has SHA-256
`d23de4f0f7e7c232682b66148dd07fb37d351e64e474efebb56818bbf7e256eb`.
Compared with attempt 48's profile (`22a7b967…`), only the 84 nominal event
origins (10 to 19 ns), preparation guard (1 to 10 ns), and diagnostic parser's
raw byte cap (16 to 32 MiB) change. Exact profile hashing closes this inheritance;
unknown altered profiles cannot select its policies. Provenance and review
records bind the actual diagnostic hash, never its parent policy hash.

Preparation still finishes at native 1 ns, up to floating-point rounding.
The measured input transition moves nine ns later. The relative analysis window
stays [-8,+8] ns, now native [11,27] ns. All preparation moves, physical ramps,
cell/source/tool identities, slew/load values, signature grids, observation
windows, numerical settings and settling/refinement/reconstruction limits remain
as in attempt 48. No measured waveform is cropped to replace a gate.

The closed inventory is events 17, 25, 33, 35, 45 and 57, slew index 0,
load indices 2, 3, 4 and 6: 24 conditions. Each requests event, initial control
and final control at three refinement levels, at most 216 requests. Four native
workers and byte-identical same-attempt reuse use the existing checked native
coordinator. Case explanations are ordered event levels 0/1/2, initial-control
levels 0/1/2, then final-control levels 0/1/2. The existing controls and all
refinement gates are required for a validated case.

## Separate resources and admission

`cell_current diagnose-preparation` is the only admitted route. Full calibration
explicitly refuses this profile; held-out precision/admission remains guarded.
The input manifest's phase limits and all existing profiles are unchanged.
The diagnostic instead constructs fixed resources: 32 MiB per raw file,
1,000,000 samples, 1 MiB per output stream, 120 seconds per child, 7,200 seconds
for the attempt, four workers, 216 requests and 16 GiB total reserved storage.
The operator must verify at least 24 GiB free immediately before launch.
Terminal and 24 case report storage is prepaid so failures can be retained
without reopening child admission. Existing retained no-follow scratch anchors,
process containment, source/deck/tool checks and ownership cleanup apply.

Before launch, require the retained sixth READY summary, verified native source
closure, fresh read-only upstream issue check under the standing provenance
assumption, unused label/output prefix, clean identified build, actual independent
affected-contract review, and its exact version-2 executable/input/profile binding.
No approval bytes or evidence are fabricated. These checks are separate from
ordinary software tests, which use synthetic data and never launch ngspice.

## Diagnostic reports and decision

The terminal artifact is `diagnostic-result.json`, with separate case reports,
all native invocation proofs, decks, raw files and diagnostic streams.
`DIAGNOSTIC_COMPLETE` requires all 24 cases validated and all 216 requests
accounted for; it never means CANDIDATE or acceptance. Failures remain diagnostic
failures at the original numerical limits.

Explain early [-8,-7] ns current/output spread and drift using the existing
settling limits, pre-ramp signed/excess energy and absolute excess-current charge,
and event/initial-control pre-ramp L1 difference at each level. Native linear
pre-ramp components are distinguished from production full-window reference
measurements (model reconstruction remains separate). These explanatory metrics add no numerical gate and cannot turn a
failed refinement into success. Retained raw files support independent replay.

Use the actual early-tail and native convergence evidence to decide whether a
full protocol amendment is justified. Do not choose a new guard or loosen limits
based on these errors. Attempt 48's model, raw baseline and saved predictions
remain retained. A future full calibration requires storage planning and fresh
predictions; held-out acceptance still needs its independent frozen-contract
check and explicit final-run approval.

The first diagnostic stopped at input provenance validation: ngspice retained its
27 ns stop time one floating-point step beyond the emitted source endpoint.
The reader now uses its existing, timestep-capped timestamp rounding allowance
only for an input source lookup outside a boundary. Raw sample times, source
knots, deck bytes, voltage checks and numerical gates are unchanged. Actual
coverage gaps still fail. The stopped attempt remains separate evidence and its
label cannot be reused.
