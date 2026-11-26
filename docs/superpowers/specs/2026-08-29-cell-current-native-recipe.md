# Task 8 license-assumption and native-recipe specification R2

Date: 2026-08-29

Specification revision: R2. Approval is recorded separately and binds this
file's exact SHA-256. This document alone is not native-run authorization.

## 1. Governing records and scope

This specification is a narrow dated amendment to Task 5/Task 8 input
readiness. It does not revise the five-cell design, event catalogue, case
counts, numerical methods, or acceptance protocol.

- Five-cell design R2 SHA-256:
  `7a076f803336e6d83fc5b029a0f49badce047ba5c65aba5c5b27d2790703749a`.
- Implementation plan R4 SHA-256:
  `38b5c8647b7567afb26e692fa6ba56dc2372cea0e0edd27640969a6bc8158c8d`.
- Reviewed source-provenance BLOCKED report SHA-256:
  `7d67c7f034861bfd3d4f6511ac5e8ef232a60ac12ef06c4b121d37a13075ff52`.
- Its 44-entry primary-source inventory SHA-256:
  `4df5a322f148289354480c1f22a1b33d2d8c75af485544ff725488225ea11a46`.
- User decision, 2026-08-29: the exact ORFS Liberty blob may be used under
  `Apache-2.0 — user-assumed; upstream unconfirmed`.
- The former Google repository answered at
  `https://github.com/google/skywater-pdk/issues/449#issuecomment-5465685522`
  that all files in the current FOSSi HD repository are Apache-2.0 and directed
  the exact question there. The current FOSSi TT Liberty SHA-256 is
  `8e78e14442062dba34d414fca6490b2f6b96038d4510d1438ca44fee31487135`,
  which does not match the pinned ORFS blob. The exact-byte follow-up is
  `https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5`.
  At this revision it is open with zero replies. Therefore the general
  Apache-2.0 statement is supporting evidence, while the exact pinned blob
  still uses the user's assumption. A later contradicting official answer
  stops future native work; it does not rewrite old evidence.

Once tracked and jointly approved, the most live work this amendment can
authorize is the already fixed 756-call readiness inventory. It never
authorizes the 6,804-call calibration, held-out
references, Task 9, Task 10 acceptance, Docker, installs, image changes, or any
final-4 action.

## 2. Durable license representation

Keep `fixtures/cell-current/input-manifest-r1.json` and readiness-1 unchanged as
historical records. Add `input-manifest-r2.json`; its input-manifest schema
version is 2. Other project record formats remain at version 1.

The R2 source entry keeps its ordinary `license` field equal to `unresolved`.
It adds exactly one structured `license_assumption` object, attached only to:

- path:
  `orfs/flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib`;
- SHA-256:
  `ec0e1067a35c8bf20b11e58d1e8ac53326067e4dac84a125cc1b917a3518d0d9`;
- ORFS commit:
  `b5dceb3c08fd30c9a1c5c0587bc6a57e0392080a`.

The object is exactly:

```json
{
  "spdx_assumed": "Apache-2.0",
  "basis": "user_assumed_with_upstream_general_statement_exact_blob_unconfirmed",
  "display": "Apache-2.0 — user-assumed; upstream unconfirmed",
  "authorized_on": "2026-08-29",
  "scope": "five_cell_current_validation_only",
  "upstream_redirect_comment_url": "https://github.com/google/skywater-pdk/issues/449#issuecomment-5465685522",
  "upstream_issue_url": "https://github.com/fossi-foundation/skywater-pdk-libs-sky130_fd_sc_hd/issues/5",
  "upstream_issue_status_at_review": "open_no_reply",
  "current_upstream_lib_sha256": "8e78e14442062dba34d414fca6490b2f6b96038d4510d1438ca44fee31487135",
  "exact_blob_matches_current_upstream": false,
  "contradictory_upstream_response_action": "block_future_native_work"
}
```

All basis, scope, status, and action values are closed Rust enums. Validation
rejects a changed path/hash/commit, a bare proved `Apache-2.0` license on this
blob, both proved and assumed SPDX values, missing/duplicate assumptions, an
assumption on another source, changed display text, unknown fields, and every
other value. Portable readiness evidence copies the complete object plus the
manifest and recipe hashes. It must not render this blob as `verified`,
`proved`, or as bare `Apache-2.0`.

The separately recorded attempt-time issue status is one of exactly
`open_no_reply`, `replied_non_contradictory`, `confirmed`, or `contradicted`.
Only `contradicted` blocks future native work. Each status records the fetched
issue/comment identities and the operator's short judgment basis; unknown or
missing values fail closed.

The runner does not make network calls. Immediately before reserving a new
live attempt label, the operator checks the official issue read-only and saves
the current status in the ignored attempt package. A contradiction blocks the
attempt. An unanswered question is allowed by the user's decision. Past
evidence retains the exact status snapshot used at its start.

## 3. Exact source recipe

R2 keeps the reviewed twelve-source snapshot: five HD cell files, four direct
PR files, the two PM3 children named by the TT corner files, and the exact ORFS
Liberty file. It adds a required `native_input_recipe`:

```json
{
  "staged_source_root": "sources",
  "scale_option": "scale=1.0u",
  "compatibility": {
    "command_line_key": "ngbehavior",
    "command_line_value": "hsa"
  },
  "model_selection": {
    "kind": "direct_tt_corner_sources",
    "process": "tt",
    "id": "direct_tt_nfet_01v8_pfet_01v8_hvt"
  },
  "liberty_corner": "tt_025C_1v80",
  "adapter_required": false
}
```

`liberty_corner` is characterization metadata. It is not used as proof of the
loaded device model. The model-selection id refers only to the direct PR
sources and later runtime model diagnostics.

All recipe fields are closed values. R2 accepts only the exact object above,
requires `adapter_required` to be false, and permits a native call only from
manifest schema version 2. Historical R1 cannot receive default recipe fields
or drive a live call.

The first four top-level `.include` entries preserve their selected relative
order in the official pinned `sky130.lib.spice` TT wrapper at PR commit
`bb8c710ff202ac6324861b4c1c1e978bbca38d2d`, SHA-256
`f5fbc01dce8a14735355c44c28eb3c99befe8cf73e42cb07bece86dcf8472c48`,
recorded in the reviewed primary-source inventory. The five cells then use the
project-fixed order from the approved design:

1. `pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__tt.corner.spice`
2. `pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__tt.corner.spice`
3. `pr/cells/nfet_01v8/sky130_fd_pr__nfet_01v8__mismatch.corner.spice`
4. `pr/cells/pfet_01v8_hvt/sky130_fd_pr__pfet_01v8_hvt__mismatch.corner.spice`
5. `hd/cells/inv/sky130_fd_sc_hd__inv_1.spice`
6. `hd/cells/nand2/sky130_fd_sc_hd__nand2_1.spice`
7. `hd/cells/mux2/sky130_fd_sc_hd__mux2_2.spice`
8. `hd/cells/clkbuf/sky130_fd_sc_hd__clkbuf_16.spice`
9. `hd/cells/edfxtp/sky130_fd_sc_hd__edfxtp_1.spice`

The two TT files recursively include their already declared PM3 children.
There is no top-level PM3 entry, `.lib` directive, `models/all.spice`,
`lod.spice`, source rewrite, adapter, alternate model revision, or ambient
search path.

The order differs from historical R1 because R2 follows the exact relative
order in the official TT wrapper. The complete snapshot hashes and dependency
graph still have to pass the existing no-symlink, no-escape, active-include,
and metadata-coordinate checks before a deck can exist.

## 4. Why compatibility changes from historical R1

Historical R1 names `ngbehavior=all`, but no runner applies it and `-n`
suppresses startup files. Ngspice 47 source shows that `.option scale=...` is
promoted to the internal `scale` variable only for HSPICE or Spectre
compatibility. The ngspice 47 SkyWater example instructs `ngbehavior=hsa`.
These facts are bound to SourceForge tag `ngspice-47` at commit
`a80f6e3e95d51534905b1f23410a951802666656` and the official release tarball SHA-256
`894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f`;
within it, `src/frontend/inp.c` has SHA-256
`8c88368b7fc0499d62b2b541321cb9c36e1a89aaec99f5a4c5a3a532cddd29db`
and `src/frontend/inpcompat.c` has SHA-256
`efc53ed01f7daec3dfc7fab6586d27fc2d7d125185539b1fd46e21a3b7815d99`,
and `examples/SkywaterOpenSourcePDK/readme.txt` has SHA-256
`c33341363cf958a8c82544b8abb9c74b582d3c4038086041fc0c789a60fc76a3`.
The source tarball and the installed executable are separate artifacts. The
source-backed behavior proof requires both the pinned source identity and the
already reviewed installed-executable identity; it does not claim that one
byte-for-byte contains the other.
The HD cell files encode widths such as `650000u`; with `scale=1.0u`, this is
0.65 micrometres. Omitting the effective scale would make those geometries
wrong by six orders of magnitude.

R2 therefore replaces the historical requested value with the source-backed
pair `ngbehavior=hsa` and `scale=1.0u`. The native child command is the pinned
absolute program `/opt/homebrew/bin/ngspice`, SHA-256
`5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511`,
followed by this exact five-token argv list:

```text
["-n", "-D", "ngbehavior=hsa", "-b", "deck.cir"]
```

`-D` is an ngspice 47 command-line variable definition processed before input
loading. This ordering is bound to `src/main.c` SHA-256
`9876f8e2d6021728558aab5ada313486abf8ebe854264f5746b4e30a1485a04a`.
The per-call effective `$scale` result is the outcome proof: the pinned
`inp.c` promotes `.option scale` only when the required compatibility mode was
already active during input loading. `-n` remains mandatory, so no local or
user startup file is read.
This argv shape is the sole narrow change to the R4 argv rule. The
manifest cannot supply arbitrary keys or values; R2 accepts only the literal
pair above. Environment clearing and the existing HOME/TMPDIR/locale allowlist
remain unchanged.

## 5. Portable per-call staging

Every call starts with a new owned run directory. Before deck creation, copy
the eleven deck-reachable files from the already verified twelve-file snapshot
into `run_dir/sources/`, preserving their relative paths. These are the five
cells, four top-level PR files, and two recursive PM3 children. The Liberty
blob is verified as part of the complete snapshot before and after every call
but is not copied into the deck staging tree. Use no-follow reads, exclusive
regular-file creation,
private directory permissions, no hard links, no symlinks, no absolute paths,
and no `..` components. Rehash every staged file and compare it with the R2
manifest.

Deck includes use only `sources/<manifest relative path>`. `CheckedRunInputs`
checks the original snapshot, staged tree, executable, and deck before launch
and rechecks all four after the child is contained. The staged tree may be
deleted only after the post-child check and evidence reservation. A mutation,
missing file, extra staged file, type change, or cleanup failure poisons the
attempt. This bounded per-call copy avoids reliance on the original private
path and does not retain roughly 15 MB times 756 in completed evidence.

## 6. Exact deck and diagnostics

The existing required SPICE title line remains the first deck line. The next
executable line is exactly:

```spice
.option scale=1.0u
```

It precedes all nine `sources/` includes. Existing fixed supply, body ties,
input sources, load, `.temp 25`, method/tolerance options, `.tran`, ASCII raw
settings, vector list, and one-input-change rules remain unchanged.

Add two fixed diagnostic-only device-subcircuit instances with all four
terminals at ground:

```spice
XPOWERSCOPE_N_SCALE 0 0 0 0 sky130_fd_pr__nfet_01v8 l=1 w=1
XPOWERSCOPE_P_SCALE 0 0 0 0 sky130_fd_pr__pfet_01v8_hvt l=1 w=1
```

The pinned PM3 bytes place the binned model cards inside their corresponding
device subcircuits, so a top-level primitive cannot safely name them. These two
instances enter the correct model scope. They draw no supply current and are
not connected to the DUT. They exist only to let ngspice report the applied
geometry and selected model. Their exact names and lines are fixed code, not
manifest strings. They and the exact `.option scale=1.0u` line remain in every
later native cell-current reference deck so readiness and later reference deck
structure do not diverge.

After `run`, a bounded marker-delimited diagnostic prints:

1. `version -v` output for the simulator's own release number;
2. `option` output for operating temperature, integration method, relative
   tolerance, and absolute current tolerance;
3. `$ngbehavior` and `$scale`, which read the internal variables that the
   parser and BSIM4 instance parser actually use;
4. `show` for the two fixed internal MOS names
   `m.xpowerscope_n_scale.msky130_fd_pr__nfet_01v8` and
   `m.xpowerscope_p_scale.msky130_fd_pr__pfet_01v8_hvt`, with model, `l`, and
   `w`;
5. `showmod` addressed through those same internal MOS names, requiring the
   exact `BSIM4` group and `Berkeley Short Channel IGFET Model-4` description,
   plus `version`, `tnom`, and `u0` sentinels;
6. the existing fixed raw write.

Use `set altshow` before `show`/`showmod` so names are not truncated. The
parser grammar is derived from ngspice 47 release source and consumes exactly
one complete block. It rejects missing, duplicate, unknown, reordered,
malformed, non-finite, extra, or mismatched fields and bounds stdout/stderr.
The display grammar is bound to `src/frontend/device.c` SHA-256
`4a6aeba84803ce847f2e204ad41517105c3684762343209021f878a39022c622`
and `src/frontend/com_option.c` SHA-256
`e4a3f960c5fc1af064792d6bc98eb0f01b7829aeff35f9689565380bf8a15941`.
`altshow` selects this full-name path; the old display path is rejected because
it truncates long names. The hierarchical-name derivation is also bound to
`src/frontend/inpcom.c` SHA-256
`5ee51218fb36937ba55ee5e395ef837b34b65133914090db78d4930dae8f5e68`
and `src/frontend/subckt.c` SHA-256
`2bbf6f248204d5bf6b82245527b860897bf2d0b3db4e35378774571a4b9ca22f`.
The exact BSIM4 group and description are bound to
`src/spicelib/devices/bsim4/bsim4init.c` SHA-256
`eef0b0d891e5d0ace62d9b5bb9feb3cb87a27f47dc9b4054f47800f0595b0b0b`.

Every numeric comparison in this block, including scale, instance geometry,
model `u0`, operating temperature, model nominal temperatures, and method
tolerances, uses only a rounding allowance implied by ngspice's fixed printed
precision. Release `47`, model version `4.5`, the two addressed internal
device names, and model group names are exact strings.
Parser fixtures record both the pinned source literal and its exact expected
printed form. No empirical or model-error tolerance is allowed.

The expected effective facts on every call are recorded in R2 and are:

- self-reported release exactly 47, while the executable SHA-256 remains
  `5845b18cd68781daf9c7bd5bbce6b1b3e212eafe58f98861199dca2cba8e2511`
  and the reviewed manifest build string remains `KLU CIDER-1.b1 XSPICE`;
- compatibility variable exactly `hsa`;
- scale variable exactly `1e-6`;
- both diagnostic MOS lengths and widths exactly `1e-6` metres within a
  rounding-only parser tolerance fixed by the printed precision;
- the addressed internal devices are exactly the two fixed names above and
  resolve successfully through their respective scoped device subcircuits;
- NFET selects exactly `sky130_fd_pr__nfet_01v8__model.58` and PFET-HVT selects
  exactly `sky130_fd_pr__pfet_01v8_hvt__model.76`;
- both model groups report exact `BSIM4` / `Berkeley Short Channel IGFET
  Model-4`, version 4.5, and model nominal temperature 30 C;
- the direct, plain-text selected-bin sentinels are NFET
  `u0=2.859798223e-02` and PFET-HVT `u0=1.250342728e-02`; these values are
  literal in the pinned `.58` and `.76` cards and require no simulator-derived
  expected value;
- operating temperature exactly 25 C;
- each loaded model's separate `showmod` nominal temperature exactly 30 C;
- the profile's integration method, relative tolerance, and absolute current
  tolerance.

With `l=1`, `w=1`, `nf=1`, and effective scale `1e-6`, ngspice 47's HSA
half-open bin pruning uniquely selects NFET `.58` at bounds
`l=[1e-6,2e-6), w=[1e-6,1.26e-6)` and PFET-HVT `.76` at bounds
`l=[1e-6,2e-6), w=[1e-6,1.12e-6)`. The selection algorithm is bound to
`src/frontend/subckt.c` SHA-256
`2bbf6f248204d5bf6b82245527b860897bf2d0b3db4e35378774571a4b9ca22f`;
the PM3 files are bound to SHA-256
`3d706d50cf2e57175aea78bcf27e4ee07d9f750b154a4b06e6090531364a831b`
and `f575eef5caea7f9638fa7e1b0078aedcf6d8513f5499b5bb79399186557881f2`.
The diagnostic model identities and parameter sentinels, combined with the
pre/post source hashes, prove that the pinned direct TT corner files loaded.
They do not claim which binned model each DUT transistor selected through its
PM3 wrapper. The Liberty label does not participate in this proof.

The scale proof is global, not limited to the grounded sentinels: ngspice 47's
BSIM4 parameter path reads the same internal `scale` variable for every MOS
instance, and the verified HD cell bytes bind each DUT width and length. The
two shown instances prove the applied numeric transform without adding supply
current; the source binding proves the same transform governs the real DUT
instances. The BSIM4 scale path is bound to `src/spicelib/devices/bsim4/b4.c`
SHA-256
`a42c76237c568710fe586797c4ac4a784d125bc982295a367454580850db2abf`
and `src/spicelib/devices/bsim4/b4par.c` SHA-256
`4bffeaf4f3bc284f4678f5169e3427ae6d2a745b8cdae7f285b56a726a98a1a5`.

The diagnostic instances are solution-neutral by construction: all terminals
are node 0, they have no DUT branch and no supply path. This is a source-level
topology fact and does not authorize an extra native comparison call.

## 7. Maximum timestep proof

Ngspice 47 has no documented CLI command that prints the transient job's
`tmax`. Do not invent one. R2 uses a composite source-and-output proof:

1. canonical deck bytes contain the exact `.tran tstep tstop 0 tmax` line and
   are hashed before and after the child;
2. the pinned release source proves that `TRANsetParm` stores the parsed tmax,
   `TRANinit` copies it to `CKTmaxStep`, and transient stepping caps the next
   delta by `CKTmaxStep`;
3. the allowed source/device closure contains no transmission-line device that
   can rewrite `CKTmaxStep`;
4. every consecutive native raw time gap is finite, strictly positive, and no greater
   than the requested tmax, using a rounding-only comparison tolerance.

Strict positivity is unchanged from the validated `Curve` contract. A repeated
native time point is therefore invalid rather than silently coalesced.
The source chain is bound to `src/spicelib/analysis/transetp.c` SHA-256
`74638410505eca660a1f5c97e7e18828760519146288a906b00c0df15962268d`,
`src/spicelib/analysis/traninit.c` SHA-256
`b320e45cbad1d69d30b853ff5662af86f9e63df6a849b9265d193d9611bc50ee`,
and `src/spicelib/analysis/dctran.c` SHA-256
`382d523b08a843469d81b14e3c08c0cd2b11509ee3470b9e3b3bce6f27157a74`.
The fixed option block sets no output-interpolation option, so the raw time
axis is not placed on an interpolated `tstep` grid. Even if later review
weakened the observed-gap part, items 1 through 3 remain the binding effective
step-cap proof.

Evidence labels this honestly as
`source_bound_and_observed_step_cap`, not as a simulator-reported tmax. A raw
gap above the limit, a changed deck, or an unreviewed device type fails the
call. If independent review finds this composite does not meet R4's effective
setting requirement, readiness stays BLOCKED and no native call runs.

## 8. Evidence and historical isolation

Readiness-1 and its source audit remain byte-for-byte unchanged. A future
readiness-2 uses a new unique label and output prefix checked absent only after
the implementation and recipe pass review.

The new portable readiness evidence always includes, for READY or BLOCKED:

- R2 manifest/profile/recipe hashes;
- exact implementation commit and measured clean HEAD, with no tracked
  changes and only the reviewed non-build untracked allowlist;
- the exact structured license assumption, its frozen review-time issue
  status, and the separately named authoritative attempt-time issue snapshot;
- all twelve source identities and the ordered nine-entry recipe hash;
- the staged-tree hash/index;
- fixed argv and executable identity;
- per-call diagnostic stream hashes and typed effective facts;
- maximum-timestep proof kind and observed maximum gap;
- typed `REPEATED_NATIVE_TIME` and `MAXIMUM_STEP_GAP_EXCEEDED` failure reasons;
- expected/completed call counts and first failed case when incomplete;
- explicit `native_recipe_approved` true only after source/recipe/code review;
- no accuracy PASS field.

A READY result requires all 756 fixed calls and every per-call proof. Any
early model, preparation, settings, resource, identity, or containment failure
publishes BLOCKED with fewer than 756 calls and cannot retry inside the same
attempt. A BLOCKED attempt records one exact root cause. Another readiness
label requires a new dated, reviewed revision that addresses that cause; label
changes alone cannot create an unbounded retry loop.

## 9. Test-first implementation and review gates

Implement in this order, showing each new focused test fail before production
code changes:

1. R2 schema/assumption/recipe rejection tests; R1 historical parsing remains
   supported and unresolved.
2. Exact nine-entry recipe and rendered-byte tests, including re-derivation of
   the first four entries from the pinned wrapper fixture, the scale position,
   `sources/` prefixes, fixed diagnostic devices, fixed control commands, and
   canonical deck-hash changes.
3. Fixed argv tests for `-n -D ngbehavior=hsa -b deck.cir`, environment
   clearing, and rejection of every altered/extra value.
4. Per-call staging tests for exact bytes, safe hierarchy, mutation, symlink,
   escape, extra-file, pre/post recheck, cleanup, and byte caps.
5. Source-derived diagnostic-parser fixtures for the full valid block, pinned
   source literals, expected printed forms, and every
   missing/duplicate/unknown/wrong field. No native test is part of the default
   suite.
6. Maximum-step composite tests for exact deck binding, allowed device closure,
   raw-gap acceptance/rejection, and explicit repeated-time rejection.
7. Readiness/evidence binding tests, including the assumption qualifier,
   the recorded attempt-time issue status and contradiction judgment basis,
   contradiction stop, 756 cap, no retry, no held-out cases, and preserved R1.

Terra performs the involved implementation. Luna may own bounded fixture and
rejection-test work. A separate Sol reviewer at high effort reviews the full
change. Findings are fixed and re-reviewed before the first live call.

After closing the Sol review/fix loop, update status and Graphify, run the full
software and protected-hash checks, commit the exact reviewed implementation,
and obtain Sol's confirmation that the clean commit contains no unreviewed
executable change. Only then perform a fresh read-only official issue check
and reserve readiness-2. Record the issue result and the operator's
contradiction judgment with its basis in the ignored attempt package. The
evidence records the implementation commit and the measured clean HEAD before
and after every child. Run the plan's first nine calls: inverter midpoint event plus
both endpoint controls at levels 0, 1, and 2. Continue to the remaining 747
calls only if all nine pass. No calibration work follows unless the full pilot
publishes reviewed READY and the plan's later prerequisites allow it.

After the native result receives its separate evidence review, update
AGENTS.md/README with that result, run the required signed-in
`graphify-semantic-update .`, verify graph health/freshness, rerun the full
software suite and protected-hash checks, and commit the evidence/status tree.

## 10. Stop conditions

Stop without a native call if Claude and Codex do not approve the exact same
tracked revision, Sol finds an unresolved issue, the official issue contains a
contradiction, any source/tool/fixture hash changes, the exact diagnostics
cannot be source-bound, or the maximum-step proof is rejected. Stop the live
attempt on its first failure. Never add an adapter, similar source revision,
weaker setting check, extra child, retry, or wider phase to make it pass.

The joint approval record binds the exact tracked specification SHA-256. The
`R2` in this document title is the amendment revision; `input-manifest-r2` is
the input data revision and is a separate identity.
