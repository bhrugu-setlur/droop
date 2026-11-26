# Five-cell source provenance audit

Date: 2026-08-29
Inspected commit: `eb57f807fb44d7c22a6e17765a4eee6200c4ed03`
Approved design SHA-256: `7a076f803336e6d83fc5b029a0f49badce047ba5c65aba5c5b27d2790703749a`
Approved plan SHA-256: `38b5c8647b7567afb26e692fa6ba56dc2372cea0e0edd27640969a6bc8158c8d`
Task 5 source audit SHA-256: `9332faae6c7d7a818ab4819bead348bc2aa1f1995d9bf65c7b61f0ddb0f71b4e`
Prepared candidate inventory SHA-256: `76e8bd0a6869c76720641c94fad3cac9c621d4799640c91eb3cda2caf7f9f40c`

## Result

**BLOCKED.** The prepared bytes prove a static five-cell/device-model graph,
but they do not prove an approvable native source recipe. No native readiness
retry or Task 8 calibration may start from this record.

Two independent read-only audits support this result:

- Terra source package SHA-256:
  `9690b91d1a9cdff617a9b985a400bc9af4cd590a2ad507736a0113a2dc7976cc`;
  deterministic inventory SHA-256:
  `4df5a322f148289354480c1f22a1b33d2d8c75af485544ff725488225ea11a46`;
  compact report SHA-256:
  `34b56fdaf016f0adb4d49c83c64237dc8db56a7ca2eea456bc4884c2e7677f22`.
- Luna ORFS/license audit SHA-256:
  `4ca90fcf0f041366803b5a387e889d8279f0fdfeff7d3439e0e674aedcb4452c`;
  scratch hash inventory SHA-256:
  `89c558a79015201f774dd07c8814d27f15617a074a7149a06ccb13d5d3279830`.

The published byte inventory is
[`2026-08-29-cell-current-source-provenance-inventory.json`](2026-08-29-cell-current-source-provenance-inventory.json).
It records 44 physical evidence files. Rehashing all 44 local files found zero
byte-count or SHA-256 mismatches.

## What is proved

### Exact five-cell sources

The five prepared HD SPICE files match fresh official raw downloads from
`google/skywater-pdk-libs-sky130_fd_sc_hd` commit
`cda3df2a40a56fbc51a320205445be338492363e` byte for byte:

- `inv_1`: 813 bytes, SHA-256
  `1099e3641c46d241852db47974540b3ad161e20e01b74f2fd5cc152627011909`.
- `nand2_1`: 953 bytes, SHA-256
  `1e2261e7a2f4e20b2ecbde8d1f16fe2071281487a83aa03846bb9f68b61ad30d`.
- `mux2_2`: 1,719 bytes, SHA-256
  `269a52c37a62358e0cb9f4bf38a8d93896621c70fbe2615b39ba05afdffb97ea`.
- `clkbuf_16`: 3,504 bytes, SHA-256
  `9b06a4257c1be90d1b1722511b7017bef75f6c70f35c876cf0857fb62968f9bb`.
- `edfxtp_1`: 3,421 bytes, SHA-256
  `e758b3843d313bd4e8c2584fe583f9fc679541d84f5b3e2110a377da1d384c5f`.

Each file calls only `sky130_fd_pr__nfet_01v8` and
`sky130_fd_pr__pfet_01v8_hvt`. Those names exactly match the two prepared PM3
subcircuit declarations. The earlier generated CDL is excluded discovery
history and is not used as evidence.

### Static device-model closure

The six required PR files match fresh official raw downloads from
`google/skywater-pdk-libs-sky130_fd_pr` commit
`bb8c710ff202ac6324861b4c1c1e978bbca38d2d` byte for byte:

- NFET mismatch: 962 bytes, SHA-256
  `24a3b29d7d7f26f99098811c31eb5497950a3aed520ab83768a96f35467fe818`.
- NFET TT corner: 66,384 bytes, SHA-256
  `0c03b2e5727c414942f1d2b27e19a68724fb84be90b2c73b361ad41779311130`.
- NFET TT PM3: 1,109,307 bytes, SHA-256
  `3d706d50cf2e57175aea78bcf27e4ee07d9f750b154a4b06e6090531364a831b`.
- PFET mismatch: 1,039 bytes, SHA-256
  `05e258ab6724c8276cc058f6dba732e8024c5f0bb79ff3131ca219143491d631`.
- PFET TT corner: 88,134 bytes, SHA-256
  `69401f9b657f9ebb20d201d39e3fbf36b68628307d6fa982168fa51db3e77b03`.
- PFET TT PM3: 1,314,282 bytes, SHA-256
  `f575eef5caea7f9638fa7e1b0078aedcf6d8513f5499b5bb79399186557881f2`.

Each TT corner has exactly one active include, pointing to its same-directory
PM3 child. The PM3 files have no further active includes. The mismatch files
define the base slope names referenced by the PM3 expressions. A static scan
found no unresolved target-prefixed name outside primitive/model names and
locally defined parameters. This proves static lexical closure only. It does
not prove that ngspice loads or evaluates the files as intended.

The prepared `models/all.spice` is not a usable shortcut. It has 36 active
recursive includes, of which only `parameters/lod.spice` is present, and it
does not include either target TT corner. Its remaining includes are unrelated
to this narrow target graph.

### Source identities and licenses

The exact HD and PR files have Apache-2.0 headers where applicable and bind to
the exact same-revision Apache-2.0 repository license bytes, SHA-256
`cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30`.

The Liberty artifact is exactly the ORFS file at commit
`b5dceb3c08fd30c9a1c5c0587bc6a57e0392080a`, path
`flow/platforms/sky130hd/lib/sky130_fd_sc_hd__tt_025C_1v80.lib`: 12,800,135
bytes, Git blob `5773657fe730d984ac06726d0addfdad80395b9b`, SHA-256
`ec0e1067a35c8bf20b11e58d1e8ac53326067e4dac84a125cc1b917a3518d0d9`.
Official ORFS history traces the file to commit
`dc5d38205cbe8210e7a9156fd662a3730979ee96`; the later pinned commit changes
only `default_fanout_load` from zero to one.

### Scale and TT source facts

The official ngspice 47 manual defines `u` as the micro suffix and `SCALE=1u`
as a geometric scaling option. The pinned PR `models/all.spice` declares
`.option scale=1.0u` at line 2. In the same pinned PR revision, the
`models/sky130.lib.spice` TT section includes the two exact target TT corners,
the two exact mismatch files and `all.spice`. Together these files prove the
upstream revision's `scale=1.0u` intent for the target devices. The five HD
cell files use values such as `w=650000u` and `l=150000u`; the PM3 subcircuits
pass formal `w` and `l` parameters into MOS devices.

The broad aggregate still cannot be included as-is because its unrelated
recursive inputs are absent. The proved upstream rule is enough for a later
reviewed narrow recipe or adapter to emit the exact scale option directly. It
does not itself bind that option to the current direct six-file candidate or
prove the simulator's effective setting.

The two selected corner paths and their PM3 children are explicitly named
`__tt`. The official PR `models/sky130.lib.spice` also places those files in
its `.lib tt` section. That aggregator is not part of the prepared 16-file
candidate, however, and the candidate has no active `.lib` or `.endl`
directive. These are source-level TT facts, not proof of effective runtime
model selection.

## Exact blockers

1. **Liberty license.** The exact Liberty bytes have no copyright, SPDX, or
   license notice. ORFS's pinned root license explicitly applies only to build
   and run scripts. Its README says platform files have their own licenses,
   but the pinned `flow/platforms/sky130hd` tree contains no license file. The
   adjacent HD/PR Apache licenses cannot be applied to this generated Liberty
   output by inference.
2. **Selected-recipe scale binding.** The upstream revision's intended
   `scale=1.0u` rule is proved. The exact direct target corpus contains no
   `.option scale`, and the current generated deck also emits no scale option.
   A dated, jointly reviewed recipe or adapter must copy that exact option
   without importing the incomplete aggregate.
3. **Approved include order and effective TT selection.** The six-file corpus
   is a plausible static closure, but no reviewed recipe approves its exact
   order or relative-path behavior. Static filenames cannot replace the
   required runtime proof that the intended models were selected.
4. **Effective simulator settings.** Operating temperature, process/model
   selection, integration method, maximum timestep, relative tolerance,
   absolute tolerance, compatibility mode, and scale still require the
   approved runtime diagnostics. No simulator invocation was allowed in this
   audit.

The missing Liberty license still prevents an exact, fully licensed source
recipe. This task therefore does not create a proposed recipe, does not revise
the approved R2 design or R4 plan, and does not consume another readiness
attempt label. The upstream scale rule is already sufficient for the later
recipe decision; no further upstream scale statement is required.

## Narrowest next permitted action

Obtain an official, revision-pinned license or provenance statement that
covers the exact Liberty blob. Asking an upstream maintainer for that statement
is an external side effect and needs the user's permission. After that fact
exists, the smallest dated recipe update can define the exact
six-model/five-cell order and copy the already proved `scale=1.0u` rule for
joint Claude/Codex agreement and independent Sol review. A separate reviewed
native readiness retry would then still have to prove every effective setting
before Task 8 calibration could start.

## Prohibited work confirmation

This audit changed no production source, dependency, fixture, approved design,
or approved plan. It did not install software, change a container image, run
Docker, run ngspice, launch a native circuit, start calibration, generate a
held-out reference, or touch final-4.
