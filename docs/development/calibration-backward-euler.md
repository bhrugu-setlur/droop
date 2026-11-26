# Uniform backward-Euler calibration experiment

This provisional method experiment is developed under the standing calibration-fix
scope. It requires actual independent final affected contract/code review, a
fresh exact version-2 binding and checked native admission. Earlier profiles,
legacy approvals and consumed evidence retain their original meaning.

Attempt 28 stopped at CLKBUF16 falling, minimum slew and maximum load, after
317 validated conditions. Unchanged production replay reproduces the middle/fine
smooth difference of 1.755406 microamps. A finest internal current dip near
79.897 ps begins with a 1.531305 fs interval, outside the unchanged 1 fs support.
Uniform maximum-step refinement did not establish full convergence. Neither
this result nor its waveform alone proves whether the remaining discrepancy is
an integration artifact or an insufficiently resolved device-model transition.

## Explicit numerical-method amendment

Use backward Euler for every one of the 6,804 event/control calculations by
setting `method=trap` and `maxord=1` at all three levels. The profile retains the
native method spelling `trapezoidal` and adds `maximum_integration_order: 1`;
together these specify backward Euler, not second-order trapezoidal integration.
This explicitly supersedes the old Gear requirement only for the exact profile
below. The old hash-bound recipe and approvals are not silently reinterpreted.

The [ngspice 47 manual, section 11.1.4](https://ngspice.sourceforge.io/docs/ngspice-47-manual.pdf)
documents this setting. Read-only inspection of the pinned release source
(SHA-256 `894e649651f1838a14095e5a5439e7d3aa63e87ede14d283173fda4fcdef675f`)
confirms the first-order branch: `nicomcof.c` uses coefficients `1/dt` and `-1/dt`,
and `niinteg.c` computes current from the difference between present and previous
charge. The selected maximum order prevents promotion to second order. No
simulator executable, device model or installation is changed.

The hypothesis is that a consistent first-order charge derivative may reduce
the sensitivity of sharp internal current features to higher-order history.
This is not a diagnosis proven by the failed traces. Backward Euler is lower
order and may require more work to meet the same errors; it is not an accuracy
shortcut. All three native refinement levels and every existing full-curve,
integrated, voltage, control and model gate must still pass. There is no
condition-specific method, retry, shift search, smoothing or limit adjustment.

Keep maximum steps [0.25, 0.125, 0.0625] ps, RELTOL 1e-5, ABSTOL 1e-12 A,
CHGTOL [5e-22, 5e-22, 2.5e-22] C, VNTOL [1e-6, 5e-7, 2.5e-7] V,
TRTOL 1 and ITL4 100. Physical inputs, all device/source identities, binary raw
encoding/decoder and the complete revision-10 representation remain unchanged.
Preserve the 1 fs reconstruction/supplemental support, 100 fs timing, all
1 microamp current/shape/resampling bounds and 1e-19 C residual-charge limit.
The 16 MiB raw cap, sample limit, 30-second child timeout, full attempt deadline
and 144 GiB reservation cap remain enforced. A larger/slower trace still blocks.

## Executable binding and verification

The exact profile alone admits the order field. Deck generation adds
`.option maxord=1` and switches the native method token everywhere. Retain the
existing `option` diagnostic's `MaxOrder` integer and verify it equals one
before effective settings become usable under this profile. Bind the observed
method independently to the level; `GEAR` or order two must fail. Original
profiles continue parsing this existing field without a new order constraint.
The retained diagnostic streams, profile and source hashes preserve the proof;
no approval record or previously measured result is rewritten.

Exact profile:
`fixtures/cell-current/reference-profile-r2-calibration-discontinuous-backward-euler-provisional.json`.
SHA-256 `82a18c19f4f6f75acd14b58520f2f04c4a4cb4376f5ce8be28e73d213d73933d`,
4,151,411 bytes. Only all three method values and the explicit order field differ
from attempt 28. Verify every rendered deck and emitted input, inherited
settings/selectors, strict profile/admission refusals, observed wrong/missing
order and wrong-method refusals, legacy behavior, and the public synthetic
binary trace route. Default tests must not launch ngspice.

Saved traces at the old method are software diagnostics, not new-setting
references. Preserve their failures unchanged. A fresh full calibration must
pass all 756 conditions and model gates. Held-out acceptance remains separately
frozen and explicitly authorized; no held-out, Task 10, R3, Docker, provisioning
or final-4 run is included.
