# Full51 precision diagnostic amendment

The user answered “ok” to the independently reviewed proposal to implement and
run the fixed 90-call baseline/VNTOL-half comparison, bounded to one hour of
native work with unchanged accuracy limits. This authorizes implementation,
checks, actual independent admission and the two arms; no repeated routine
start-step permission is needed. It authorizes no qualification, full
calibration, model, held-out references or acceptance.

The original proposal and its pending-authorization status remain immutable:
proposal `1262304d`, independent review `91842bed`, seal `3270e84d` in
`2026-10-14-cell-current-full51-precision-proposal`. The separate
[approved scope record](../../fixtures/cell-current/full51-precision-approved-contract.json)
binds those originals and the user's actual reply; its SHA-256 is
`702a1cbfde55a960cf4d1966943b714b52aac48015e5cc6e210b4a7ec7963202`.
Legacy approval bytes and original profiles/results are unchanged.

Use exactly **13/0/1, 34/1/3, 34/1/6, 47/6/4, 71/1/1**, in that order, with
switching, initial control and final control at three levels: 45 fresh calls per
arm, no aliases or prior-run reuse. No retries, subsets, resume, arbitrary
runtime overrides or adaptive settings are allowed. Labels are fixed, unused
and consumed once: `full51-precision-baseline-20261014-r2-1` and
`full51-precision-voltage-half-20261014-r2-1`.

Baseline uses the original `2e10a1cc` profile and frozen matrix `efb923bf`.
The [half-voltage profile](../../fixtures/cell-current/reference-profile-r2-full51-precision-voltage-half.json),
SHA-256 `2b73db2787d026006243525d986bf93bf199b8d35d8b38ad5bbb6ee74cd6ba93`,
inherits the same numerical/representation settings and multiplies VNTOL by
exactly 0.5 in each role and level. Its diagnostic scope marker replaces the
parent's calibration scope marker. Frozen matrix `5964cedc` requires every deck
to differ from baseline only in VNTOL. Both matrices and all accuracy,
reconstruction, timing, current-shape and resource limits remain as reviewed.
The new profile cannot enter the broader calibration/qualification routes.

Keep four workers, 120-second sleep-inclusive child bounds, 1,800 seconds and
4 GiB per arm, 32 MiB/one million samples per raw output, 1 MiB per stream/case
and 8 MiB per terminal. Require more than 40 GiB free before the protocol,
AC/open lid, exact sources/tool/input identities, unused labels/prefixes, a
checked clean identified build and an actual version-2 review. Freeze and verify
all 90 decks before native launch. Preserve the retained no-follow anchors and
exact owned-process cleanup; do not touch unrelated processes or evidence.

The baseline must close with all 45 calls returned and exactly reproduce the
original five invalid states, reasons, peaks and diagnostic metrics. Its strict
replay is compared against the retained original bytes bound by `1348aede`.
The tighter arm additionally requires its owned baseline attempt, terminal,
strict replay and closed-producer verification record through retained
no-follow handles. A success flag alone cannot open that arm. Baseline mismatch,
identity, native-process, admission or deadline failure stops the protocol and
preserves closed partial evidence. Numerical comparison failures remain
failures; complete the frozen five-condition inventory and retain its outcome.

Actively supervise each real terminal. Automatically begin strict saved-data
replay and exclusive evidence capture at closure; independently audit and seal
both outcomes. A passing tighter arm covers these five conditions only and is
a precision-test result, not a model or a full-grid pass. Preserve the original
full51 blocked baseline and its host-condition limitation, accepted calibration48
and saved predictions. Default software tests launch no native simulator.

## Simple Explanation

Run a small controlled comparison with original settings and tighter voltage
precision. Keep the accuracy checks fixed and require the original failures to
reproduce before trying the tighter setting.
