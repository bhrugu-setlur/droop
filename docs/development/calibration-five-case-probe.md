# Fixed five-case recovery probe

The user approved the reviewed amendment with “yes” after the 690-case
qualification failed at 35/0/3. Approval covers the separate guarded five-case
probe and its implementation/checks, not qualification, full calibration or
held-out acceptance. Existing four-case and qualification approval bytes,
profiles, routes, limits and evidence remain unchanged.

Use only the complete previously passing `mux-charge-quarter-clock-125fs`
setting. Coordinates, in order: 28/3/0, 34/1/1, 34/2/1, 34/2/2, 35/0/3.
Switching and both controls at all three levels require 45 requests, 39 fresh
native calls and six identical-deck uses within this attempt. Do not reuse
references across attempts, retry, resume, select subsets, use runtime overrides
or adapt settings after results.

The exact profile changes only the scope marker of the previous quarter/125 fs
diagnostic profile. MUX CHGTOL is 2e-22 C with original VNTOL; clock auxiliary
collinear source spacing is 125 fs, VNTOL is [1.25e-7, 6.25e-8, 3.125e-8] V,
and CHGTOL is 4e-20 C. Preserve every physical input, current representation,
comparison algorithm, 1 fs jump-estimation width and numerical gate.

Frozen identities:

- [Profile](../../fixtures/cell-current/reference-profile-r2-five-case-probe.json):
  `9c0c2b7b7ad4961c6a9e6a4de703b6f8731df796126731b9369b5c140179dde4`.
- [Approved proposal bytes](../../fixtures/cell-current/five-case-probe-approved-contract.json):
  `600bb247e810fc03ca0214ec8b97bdb84a85ee9f5411dcd7b169c8a4978b1e1e`.
  Preserve the original proposal status; actual authorization and reviews are
  separate records bound at native admission.
- [45-request matrix](../../fixtures/cell-current/five-case-probe-deck-matrix.json):
  `5859656ad441d34cce10c6fcceab4e095f997d1f28158be8b8007f157126d665`.

Native route: `probe-source-point-five-case`. Require checked implementation,
actual independent code and final measurement reviews, a clean identified build
reproducing all frozen deck bytes, actual version-2 binding, READY-6, fresh
source/tool/provenance checks, an unused label, AC power and an open lid.
Bounds remain four workers, 120-second sleep-inclusive child timeout,
1800-second whole-runner timeout, 32 MiB/raw, one million samples, 1 MiB per
stream/case/terminal and 4 GiB aggregate attempt. Free disk must strictly exceed
39 × 32 MiB + 32 GiB = 35,668,361,216 bytes immediately before launch.

Supervise the scientific terminal and immediately replay saved data, preserve
all original records/raws/decks/streams/proofs/sources and directory inventories,
independently review the actual evidence, and seal the archive. All five cases,
45 returned requests, 39 fresh calls, six aliases and every numerical/resource
check must pass. Otherwise the result is BLOCKED; CLI exit zero is not a pass.
The terminal never publishes a candidate model or admits a larger measurement.

## Simple Explanation

Try the other setting that passed the earlier small test, adding the one case
that failed the larger test. Keep the accuracy rules fixed and preserve the
actual result before deciding the next measurement.
