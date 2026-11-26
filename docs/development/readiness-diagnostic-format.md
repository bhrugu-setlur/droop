<!-- Purpose: Records the approved correction to the checked R2 diagnostic display contract. -->

# R2 diagnostic-format amendment

Status: **software implementation approved by the user on September 5, 2026**.
The user explicitly approved this amendment in the conversation. This does not
authorize another simulator attempt.

The second authorized [native attempt](../benchmarks/results/2026-09-05-cell-current-native-readiness-r2-2/result.md)
retained enough output to identify a mismatch between the pinned simulator and
section 6 of the [frozen native recipe](../superpowers/specs/2026-08-29-cell-current-native-recipe.md).
That recipe requires exact `BSIM4` naming and claims `altshow` prevents model-name
truncation. The actual pinned executable reports `BSIM4v5` and truncates the
`showmod` model-table label. The same stream reports scoped full model names
and model nominal temperature in Kelvin. These cannot be silently reinterpreted
under the existing hash-bound approval.

## Approved correction

Apply this correction only to the active amended readiness input pair with a
matching version-2 review. Keep the original recipe, approval and fixture bytes
unchanged, and preserve legacy-route semantics. No new review framework or
experimental R3 entry point is introduced.

1. Retain original bounded stream bytes and their hashes. Permit carriage returns
   in surrounding progress output, while keeping the complete marker-delimited
   diagnostic block in its strict printable-ASCII/line-feed grammar. Do not strip
   control characters from the block or normalize markers. Continue requiring
   exactly one ordered set of all markers across the bounded stream; reject
   duplicate, missing, unknown-in-block or malformed markers and other controls.
2. Require the two exact complete scoped model names in `show`:
   `xpowerscope_n_scale:sky130_fd_pr__nfet_01v8__model.58` and
   `xpowerscope_p_scale:sky130_fd_pr__pfet_01v8_hvt__model.76`.
   The diagnostic internal device names and selected bin suffixes remain fixed.
   Do not accept arbitrary prefixes, unscoped alternatives or shortened `show`
   model names on this route.
3. Require exact group `BSIM4v5`, the existing exact group description and version
   4.5. Interpret its `tnom` query in Kelvin, convert with the existing 273.15
   offset, and require the same 30 Celsius nominal temperature. Use only the
   source-defined six-significant-digit display rounding allowance in the
   printed unit; do not add empirical tolerance. Operating temperature remains
   25 Celsius and all method/tolerance/geometry/scale/u0 checks remain fixed.
4. Preserve the full-name proof from `show`. For the corresponding `showmod`
   section, require exactly the source-defined first 21 characters of that same
   fixed full scoped name, plus the exact group, ordered fields and sentinels.
   The abbreviated table label is not independent model identification. Its
   association relies on the fixed checked deck querying the identical internal
   instance, the complete `show` name, the release-source selector, and the exact
   retained deck/tool/source identities. Reject swapped scopes, a wrong bin in
   the full name, missing full-name proof, unexpected table widths, extra rows,
   duplicated sections and unaddressed output. Do not change the deck commands.

The saved second attempt remains BLOCKED forever. Replay of its saved diagnostic
stream is software verification only, not retroactive readiness acceptance.
The earlier source-derived fixture remains historical evidence and must not be
silently overwritten with measured output.

## Source basis

The release-47 [display implementation](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/frontend/device.c)
prints the complete model name in the instance branch, but routes the model
branch through a precision-limited string printer even with `altshow`.
The [display header](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/frontend/device.h)
sets `DEV_WIDTH` to 21. The [selector](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/frontend/gens.c)
filters the exact addressed device and keeps its model association.

The [BSIM4v5 registration](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/spicelib/devices/bsim4v5/bsim4v5init.c)
names the device group. Its [model setter](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/spicelib/devices/bsim4v5/b4v5mpar.c)
adds the Celsius-to-Kelvin offset; its [model query](https://raw.githubusercontent.com/imr/ngspice/ngspice-47/src/spicelib/devices/bsim4v5/b4v5mask.c)
returns that stored temperature. Exact fetched file hashes are retained in the
[observation inventory](../benchmarks/results/2026-09-05-cell-current-native-readiness-r2-2/diagnostic-source-observation.json).
`device.c` matches the already frozen source digest; its interpretation in the
recipe, rather than those source bytes, was incorrect.

## Implementation and verification

Make one coherent parser/binding correction, fake-test the exact retained stream
and the failures listed above, then run one full handoff check and final review.
Ensure old-route behavior remains unchanged. Prepare one clean build and a new
version-2 record binding its exact code, inputs and executable. Existing input
snapshots, raw budgets, scientific limits, process containment and immutable
publication rules remain unchanged. No simulator retry, source provisioning,
calibration, held-out reference, Task 10, Docker or final-4 is authorized by
approval of this software amendment.

The implementation selects the format from the exact amended manifest identity
and verifies the exact profile again when binding parsed settings. Existing
checked admission still requires the matching version-2 review/build identity.
The new `ngspice-47-r2-readiness-diagnostic.txt` fixture is an exact byte copy of
the archived second attempt's native stdout (3,200 bytes; SHA-256
`03f150cc31a5c680ddcfca15d6ffb3618a1c6d129a469bea3dc732c35ad0771d`).
It includes the progress carriage return and is used only for software replay.
The original `ngspice-47-r2-native-diagnostic.txt` fixture remains unchanged.
