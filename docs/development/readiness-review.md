<!-- Purpose: Defines the user-authorized single-review readiness record and preserves scientific and execution requirements. -->

# Readiness review, version 2

The project-wide review policy applies on every branch. The runtime format and
`tools/review-record` are implemented with the cell-current feature; use them
when that feature is present. This document does not add the feature to an older
checkout or authorize copying unfinished implementation into Main.

On September 4, 2026, the user approved implementing the workflow audit's
simplifications. This amendment removes model-specific review selection and
repeated procedural approval packaging from the active development workflow.
It introduces a versioned operator record for the existing checked readiness
runner. It does not assert that a review or measurement has already occurred.

## One review and one run identity

Finish the implementation and deterministic checks, then obtain one independent
review of the complete change. Fix substantive findings. Record the reviewed
implementation commit and the SHA-256 of the actual review artifact. The
reviewer's name/tool can be stated in that artifact; runtime uses the portable
role `independent`, without requiring a particular model or model agreement.

Use the existing `--implementation-review` argument with this closed JSON
shape, keeping the record outside the measured checkout:

```json
{
  "format_version": 2,
  "implementation_commit": "<40 lowercase hex characters>",
  "independent_code_review_sha256": "<64 lowercase hex characters>",
  "reviewer": "independent",
  "verdict": "approved",
  "native_recipe_spec_sha256": "<original approved R2 specification hash>",
  "native_recipe_approval_sha256": "<original approved R2 approval hash>",
  "reviewed_non_build_untracked_allowlist": [],
  "run_identity": {
    "input_manifest_sha256": "<hash of exact manifest bytes>",
    "profile_sha256": "<hash of exact profile bytes>",
    "native_tool_sha256": "<manifest's approved native executable hash>",
    "executable_sha256": "<hash of the built readiness executable>",
    "executable_byte_len": 1
  }
}
```

The illustrative size must be replaced with the measured length. The record
is bounded to 64 KiB; the readiness executable must be nonempty and at most
64 MiB. Input/profile hashes bind the exact source closure, settings,
phase inventory and resource budgets. The runtime compares these identities
before reserving an output label or launching a native child. Binary hashes
and lengths belong to each record, not new Rust constants for each build.

One record describes one reviewed implementation and run setup. It is a
procedural assertion, not authentication of a human or AI reviewer. Never
fabricate an approval or infer that any file containing an approval string
is an independent review. This amendment does not grant native execution
authority; the existing issue-status, provenance and operator authorization
requirements still apply.

Package an existing independent review after the reviewed commit is finalized:

```sh
tools/review-record \
  --approved-review-artifact /external/actual-review.txt \
  --reviewed-commit FULL_40_CHARACTER_COMMIT \
  --runner target/release/cell_current \
  --output /external/readiness-review.json
```

Replace the illustrative paths and commit. The helper calculates exact hashes
and lengths, checks that HEAD matches the supplied commit and the checkout is
clean, and creates an external record without overwriting existing files. It
does not run a review, authenticate its author, or launch measurements. An
unfinished dirty branch cannot produce a valid finalized record through it.

## Historical compatibility and active scope

Legacy records retain their original format and `gpt_5_6_sol` role. Version 2
is explicit and requires both the independent role and complete run identity;
unknown versions, missing identities and mismatched inputs fail. Existing
R2 specification and approval hashes remain mandatory in both formats.

The user-approved [run-input amendment](readiness-run-inputs.md) adds one exact
readiness-only manifest/profile pair and selects the installed regular-file
native executable path for that pair. It requires version 2 with matching run
identity. Legacy records and the original input pair keep their original path
semantics. `tools/review-record` defaults to the amended pair; use explicit
`--input-manifest` and `--profile` paths when packaging the original pair.

The user-approved [diagnostic-format amendment](readiness-diagnostic-format.md)
corrects the pinned simulator's display interpretation for that same amended
pair. It preserves the original recipe/approval bytes and legacy parser route;
the version-2 record binds the corrected implementation and executable. No
numerical budget or native-run authorization changes with this amendment.

The user-approved [settling-window amendment](readiness-settling-window.md) adds
one exact provisional profile for the same amended manifest. Version 2 binds its
exact profile bytes. The preceding amended pair and legacy pair remain valid;
unknown profile bytes fail admission. The amendment changes only the uniformly
applied preparation-settling observation window and grants no run authority.

The user-approved [calibration run-input amendment](calibration-run-inputs.md)
adds a separate exact calibration pair. Its checked native command requires a
version-2 review of the finalized calibration implementation and the exact
retained sixth READY summary. Package this pair with explicit
`--input-manifest fixtures/cell-current/input-manifest-r2-calibration.json` and
`--profile fixtures/cell-current/reference-profile-r2-calibration-provisional.json`.
The helper's readiness defaults and previous review records remain unchanged;
software approval does not authorize a calibration measurement.

The [calibration time/grid amendment](calibration-time-grid.md) adds an exact
refined provisional calibration profile. Its version-2 record must bind those
selected profile bytes; earlier records and readiness admission remain unchanged.

The older R3 requirements JSON, specification, review transcripts and private
Git-admission implementation remain historical/experimental material. Do not
rewrite their hashes, claim that they approved this amendment, or continue
their multi-model/G/H packaging as a routine prerequisite to development.
This version uses the existing checked R2 readiness route; it does not expose
or silently relax the unfinished R3 provisioning/admission entry points.
Any future work using those entry points must satisfy their own remaining
technical preconditions or explicitly replace them.

## Safeguards retained

- The reviewed clean implementation identity and existing per-call checks.
- Approved source/input/tool identities, settings and bounded fixed execution.
- Descriptor-based evidence operations, safe owned cleanup and immutable outputs.
- The exact 756 readiness, 6,804 calibration and 3,024 acceptance inventories.
- Calibration/held-out separation, convergence and endpoint controls, frozen
  numerical limits, predictions before held-out references and final acceptance
  authorization.
- Historical final-4 results, consumed labels and honest limits on claims.

No repeat requirements review is needed for a helper, documentation edit,
unchanged input snapshot, graph refresh or model-name change. A changed
scientific contract still needs its explicit experiment-boundary review.

The [calibration breakpoint amendment](calibration-breakpoints.md) selects the
next exact calibration profile and reviewed source rendering. Its review record
must use that explicit profile path; earlier approvals remain unchanged.

The [calibration precision amendment](calibration-precision.md) adds the next
exact provisional profile, tighter numerical settings and observed-option checks.
Its version-2 record must bind that profile and the newly reviewed build.

The [charge-tolerance refinement](calibration-charge-tolerance.md) selects the
next exact calibration profile after the precision attempt stopped. It retains
all pass limits and requires a newly bound version-2 record.

The authorized [discontinuous-current development amendment](calibration-discontinuities.md)
adds an explicit comparison/profile/model version. It requires one complete
independent contract/code review and an exactly bound version-2 record before
measurement; it leaves earlier results and the separate acceptance gate intact.

The [R2 solving-tolerance restoration](calibration-newton-tolerances.md) adds the
next exact discontinuous-current profile without changing comparison limits.
Its version-2 record must bind its newly reviewed implementation/profile pair.

The [local-slope classification correction](calibration-discontinuities-v2.md)
selects revision 2 through a new exact profile. It preserves both revision-1
routes and every pass limit, with a fresh reviewed version-2 run binding.

The [calibration final-state window correction](calibration-final-settling.md)
adds the next exact provisional calibration profile. Its unchanged checked route
requires a newly bound review/build record; legacy windows remain unchanged.

The [calibration raw-comparison amendment](calibration-raw-first.md) adds an
explicit current-comparison route and exact provisional profile. Its fresh
version-2 review record binds the reviewed route and executable.

The [calibration preparation-window correction](calibration-prepared-window.md)
adds the next exact provisional profile. The existing checked route requires its
newly reviewed build/profile binding and leaves all earlier windows unchanged.

The [calibration preparation guard](calibration-preparation-guard.md) adds one
exact provisional calibration profile that moves preparation earlier while
preserving the full comparison window and numerical limits. It requires a
fresh reviewed build/profile binding; historical readiness is not a measurement
of this new preparation timing.

The [classification-scale charge refinement](calibration-fine-charge.md) adds an
exact calibration profile with tighter CHGTOL settings and unchanged scientific
limits. Rendering and observed diagnostics use the same fixed schedule; a fresh
reviewed build/profile binding is required before measurement.

The [transient iteration amendment](calibration-transient-iterations.md) adds one
exact provisional calibration profile requesting ITL4=100 and requiring its
observed diagnostic to match. It preserves the fine-charge accuracy schedule,
all pass limits and resource caps, and requires a fresh version-2 build/profile
binding after the actual independent affected review. Earlier profiles and
legacy approval bytes remain unchanged.

The [classification-scale charge schedule](calibration-charge-scale.md) adds one
exact provisional calibration profile between the previous charge schedules.
Only CHGTOL changes; all scientific pass limits, other settings and resource caps
remain unchanged. Its actual final independent review and exact version-2 binding
precede any fresh measurement; earlier profile and legacy approval bytes remain
unchanged.

The [coarse charge refinement](calibration-coarse-charge.md) adds one exact
provisional calibration profile that tightens only the coarse charge allowance.
Both finer calculations and all scientific pass limits remain unchanged. An
actual final independent review and fresh exact version-2 binding precede its
native use; legacy approvals and previous profile bytes remain preserved.

The [input-corner reconstruction amendment](calibration-input-corners.md) adds an
explicit revision-4 profile with unchanged native calculations and numerical
bounds. It requires the actual independent affected contract/code review and a
fresh version-2 binding before measurement; prior profiles retain their original
estimation times and all consumed evidence remains unchanged.

The [raw-excursion amendment](calibration-raw-excursions.md) adds explicit revision 5.
It retains unresolved finite excursions as raw data under the existing comparison,
resampling and size bounds. Actual independent affected review and a fresh exact
version-2 build/profile binding are required before native use; earlier profile
semantics and all consumed evidence remain unchanged.

The [mixed-comparison amendment](calibration-mixed-comparison.md) adds explicit
revision 6 for unequal detected jump counts. It retains unmatched features as
fully checked raw data, explicitly distinguishes unperformed unmatched jump
checks, and preserves independent signature gates. Actual independent final
review and a fresh exact version-2 build/profile binding precede native use;
older profile behavior and all consumed evidence remain unchanged.

The [split-step classification amendment](calibration-aggregate-steps.md) adds
revision 7, detecting bounded monotone changes spread across multiple raw steps
and retaining every prescribed input corner as a comparison time-map anchor.
All original candidates, numerical bounds and native settings remain unchanged.
Both pair comparisons and independent signatures use the exact new classifier.
Actual final independent review and a fresh version-2 profile/build binding are
required before native use; previous profiles and evidence retain their meaning.

The [raw-excursion timing amendment](calibration-excursion-timing.md) adds explicit
revision 8. Uniquely matching independently detected raw candidates retain their
timing landmarks while every raw sample and existing error bound stays checked.
Independent signature construction and native calculations are unchanged. Actual
final independent review and a fresh exact version-2 profile/build binding are
required before native use. Earlier profiles and evidence retain their meaning.

## Calibration revision 9: cluster-edge estimation

The [explicit estimation amendment](calibration-cluster-estimation.md) preserves
the original reconstructed interval and numerical limits while moving the
one-sided probes outside independently detected cluster edges. It applies only
to profile `df0cde7e1f28dc14f465507581a0acb32288279df4c2f8371661bdc5d1347ebb`. Earlier profiles and approval records retain their semantics.
The continuing calibration-fix authorization covers development and fresh
calibration after passing relevant checks and the actual independent final
contract/code review bound to the clean commit and runner. Held-out acceptance
and the other excluded measurement routes remain guarded.

## Calibration finest-level charge refinement

The [finest-charge amendment](calibration-finest-charge.md) changes only the finest
CHGTOL to 1.25e-22 C under exact profile
`5212ab4387e328a36cc34bac172b65b5e9e8d10d2563c8ffe5db0b0fdeb0109b`.
Revision-9 representation, all pass limits and both coarser calculations remain
unchanged. Standing calibration-fix authorization covers a fresh calibration
after software checks, actual independent final contract/code review and exact
version-2 binding. Prior native traces cannot serve as new-setting references.
Legacy approvals and the separate held-out acceptance boundary remain unchanged.

## Calibration binary timestep experiment

The [binary timestep amendment](calibration-binary-step.md) explicitly changes
only the newly identified calibration profile's native raw encoding and maximum
timesteps, restoring attempt-24 solving tolerances. Its lossless little-endian
binary64 parser preserves strict identity, dimensions, finite-value, time and
resource checks; all scientific limits and revision-9 mathematics remain fixed.
The original recipe's ASCII requirement and all earlier approvals retain their
original scope. Actual independent affected contract/code and deserialization
review must cover the explicit new-format amendment, exact clean build/profile,
runner and archive helpers before fresh version-2 binding and checked native use.
Old-trace conversions are software diagnostics only, never new-setting references.

The provisional [revision-10 supplemental raw timing amendment](calibration-supplemental-timing.md)
requires the same actual independent final contract/code review and exact new
profile/build binding before native calibration. Its additional per-trace
candidate floor changes raw timing metadata only; original reconstruction
failures, all represented values and every acceptance/resource limit remain.
This is a scoped amendment under standing calibration-fix authority, not a
reinterpretation of any earlier profile, approval or failed result.

The [uniform timestep refinement](calibration-refined-step.md) halves all three
native maximum steps while preserving revision-10 representation, tolerances,
inputs, encoding and every scientific/resource limit. Exact profile
`307e0510f636b33eb2255e0eb6aae142712c95a962a35832f66d4d6d0b1120cb`
requires actual independent final review and a fresh version-2 binding under the
standing calibration-fix authority. Old traces are not new-setting evidence;
all conditions must pass a new checked calibration attempt.

The [backward-Euler method amendment](calibration-backward-euler.md) explicitly
changes only the exact new calibration profile to `method=trap, maxord=1`.
Observed method and maximum order must both match before effective settings
are admitted. All inputs, timesteps, tolerances, revision-10 comparisons and
scientific/resource limits remain fixed. Actual independent final review and
a fresh exact version-2 binding remain prerequisites under standing calibration
fix authority. The older Gear recipes/approvals and held-out boundary retain
their original scope; no old traces become new-setting references.

The September 14 user-authorized [bounded parallel calibration amendment](calibration-parallel.md)
adds a two-worker, collect-numerical-failures route only for its exact new
backward-Euler calibration profile. Its final version-2 review must bind the
parallel scheduler, shared resource accounting, cancellation, failure evidence
and archive verification along with the integration experiment. Legacy
readiness/calibration records and held-out approval boundaries remain unchanged.

The [fine-grid recovery amendment](calibration-fine-grid-recovery.md) binds the
new solver settings and raw-preserving finite-corner policy to one new exact
profile. Standing calibration-fix authorization covers the bounded screen and
fresh calibration after the required checks and actual independent exact-build
review. Earlier approvals, numerical pass limits and held-out gates stay fixed.

The [EDF step-spacing amendment](calibration-edf-step.md) selects a new exact
calibration profile with fixed EDF charge tolerance and 62.5 fs auxiliary source
points. It preserves every earlier profile and approval, all physical inputs,
comparison and pass limits. The complete direct-production qualification, actual
independent final review and fresh version-2 profile/build binding precede any
new official calibration under the existing standing recovery authority.

The [EDF half-step amendment](calibration-edf-half-step.md) adds the separate
31.25 fs candidate after the 62.5 fs screen failed two original curve gates.
It preserves every earlier profile/approval, physical input, comparison and
accuracy/resource limit. Its full direct-production qualification, actual
independent final review and fresh version-2 binding precede official calibration
under the same standing recovery authority; held-out acceptance is excluded.

The [NAND baseline recovery amendment](calibration-nand-baseline.md) restores
only NAND simulator RELTOL to the retained full51 setting in a separate exact
profile. Its fixed nine-call regression probe, unchanged ordered 690-condition
qualification, actual independent review and final storage/admission checks
precede a fresh full run. Earlier profiles, failed evidence and every physical
input, scientific pass limit and held-out boundary retain their meaning.

The [EDF tighter-charge amendment](calibration-edf-charge2e20.md) adds a separate
exact profile with fixed EDF CHGTOL 2e-20 C and retained 31.25 fs source spacing.
Its 41-condition diagnostic passed; the broader exact production qualification
and actual admission review remain mandatory. Older profiles, approval bytes,
physical inputs, comparison gates and resource limits retain their meaning.
