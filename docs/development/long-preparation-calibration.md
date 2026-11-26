# Full calibration with longer preparation

This separate candidate follows the successful 24-case
[settling diagnostic](long-preparation-diagnostic.md). The October 7 instruction
to proceed authorizes preparation of the full profile and protocol. It does not
turn the diagnostic approval into permission to launch a full measurement.
The previous candidate, predictions, profiles, approvals and sealed evidence
retain their bytes and meaning.

## Fixed candidate

The [full profile](../../fixtures/cell-current/reference-profile-r2-calibration-fine-grid-long-preparation-provisional.json)
has SHA-256
`e075447374ab8d80910662e44aa2bd291b74f00ad98ee408506ec09e43fd2211`.
It contains the diagnostic's exact settings plus the closed
`calibration_preparation` marker. All 37,044 generated decks must match the
diagnostic profile byte for byte; there are 13,020 distinct decks.
The diagnostic profile still cannot admit full calibration, and its review
record cannot approve this candidate.

Compared with accepted calibration 48, nominal event origins move from 10 to
19 ns and the preparation guard from 1 to 10 ns. Preparation finishes at native
1 ns, up to floating-point rounding. Physical preparation moves, ramps and
slew/load coordinates retain their meaning. The analysis window remains
[-8,+8] ns, now native [11,27] ns. The numerical policy is exactly calibration
48's policy, including all current, voltage, control, refinement, reconstruction
and timing limits. No waveform crop replaces a gate.

The full route reserves 32 MiB per native raw file, matching its parser bound.
The manifest and all earlier profiles are unchanged. All other full resources
remain: 1,000,000 samples, 1 MiB per stream, 120 seconds per child, four workers,
37,044 requests, 1,111,320 seconds total wall limit and 768 GiB storage ceiling.
Byte-identical same-attempt reuse is mandatory. Worst-case reservations for
13,020 native calls and 24,024 reused calls fit the retained total storage
ceiling; this does not mean the Mac has that much free space.

## Qualification before a full launch

Freeze the [686-condition inventory](../../fixtures/cell-current/long-preparation-qualification-conditions.json),
SHA-256
`32cc1aee39f67a79ab9b9cfeaca8f9bf2725fb9915aa9b87eac5eeb705f089e1`,
before generating fresh traces. It is the ordered union of all 84 events at
the four grid corners and center, the retained 398-condition EDF control and
regression screen, and the previous 24 diagnostic cases. All three roles and
levels are required: 6,174 requests. This covers all five cells and preserves
all distinct EDF control decks. It is a qualification screen, not a model
or held-out accuracy result.

The ignored `export_long_preparation_qualification_decks` test exports this
exact inventory without launching ngspice. It requires the full candidate and
refuses replay overrides. Use the fully checked identified binary, save its hash
and the complete matrix, and verify every deck and distinct-deck count. Native
execution must then use fresh traces, fixed settings, no retries or overrides,
bounded processes and retained source/scratch ownership checks. Require all
686 cases and every resource check to pass under one strict saved-trace replay.
The 24 overlapping cases must reproduce the retained diagnostic results under
identical decks/settings. Keep every failed outcome; do not change the timing
or numerical limits to obtain a pass.

The subsequent October 7 “ok go” authorizes this frozen 686-case native
qualification. The dedicated `cell_current qualify-preparation` command admits
only the exact full candidate and inventory, with the retained READY/review/issue
checks. Its separate limits are four workers, 120 seconds per child, six hours
total, 32 MiB raw, 1,000,000 samples, 1 MiB per stream, 6,174 requests and a
256 GiB attempt ceiling. Case reports are prepaid at 1 MiB each and the terminal
at 8 MiB, so fatal failures still retain all outcomes. Free space immediately
before launch must exceed 2,574 distinct decks × 32 MiB plus 32 GiB:
120,728,846,336 bytes. No retry, subset or override is accepted. The terminal is
`qualification-result.json`; no model is constructed. This authorization does
not start full calibration or held-out acceptance.

Before any native qualification, identify a clean build, confirm the READY-6,
source/tool and fresh issue identities, obtain the independent measurement
contract check and the authorization for this inventory and resource protocol.
Before full calibration, also require the successful qualification evidence,
the actual independent final admission review and its version-2 record binding
the exact commit, executable, manifest and full profile. Verify the unused label
and output prefix, and free space immediately before launch. No approval or
qualification record is manufactured by implementing these routes.

## Storage and expected duration

The retained preparation record pairs all 216 diagnostic requests with
calibration 48. The largest raw-size expansion is 1.499971; calibration 48
retains 106.324 GB of raw output. Applying that largest factor to all raw files,
adding a 10% raw margin and explicit deck/proof/report/model allowances gives a
planning footprint of 184.072 GB. The existing free-space rule (1.5 times the
estimate plus 8 GiB and 64 MiB) requires 284.766 GB, about 265.2 GiB.
This is a planning estimate, not a hard worst-case bound. The diagnostic sampled
three cells; the broader qualification must confirm or increase the estimate.
Do not reduce the margin merely to make launch possible.

Only superseded raw outputs may be retired under the existing retention rule:
first write their path, size and SHA-256 removal manifests, keep the original
seals and all non-raw evidence, and check every duplicate before unlinking it.
Keep accepted calibration 48, diagnostic 2, week-one evidence and live baselines
32/37. Retire redundant build worktrees only after their owner and retention
audits. Recheck actual free space; APFS clones are not additive reclaimed bytes.

Calibration 48 took about 10 hours 8 minutes of awake time. The longer transient
suggests roughly 15–20 hours for the full run, after qualification; this remains
an estimate until broader cell timings are measured. Sleep, storage pressure
or a fixed child timeout can extend or block the run.

After a new full candidate is archived and independently checked, repeat
calibration-only interpolation diagnostics and save fresh held-out predictions.
Freeze the model and final acceptance contract before generating any held-out
references. The independent frozen-contract check and explicit final acceptance
approval remain separate.
