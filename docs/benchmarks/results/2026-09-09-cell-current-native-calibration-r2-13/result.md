# Native calibration attempt 13: BLOCKED

Attempt `calibration-20260909-r2-13` ran independently reviewed clean build
`d9281f275e311b9446c064ed8c79751e7a4688d2`, runner SHA-256
`a60a3051e680c68826bee60f901abf3f569fa3df863f9c3f7cf1288b79633a82`,
with unchanged prepared profile SHA-256
`c384f1e036743b906c65cbcfa78efca4a1bc98287638ad87440797879c8a3eff`.
It completed at 2026-09-09 14:42:38 UTC after 2,287.64 recorded monotonic seconds.

The coordinator validated 99 of 756 conditions and completed all 900 launched
native calls with returned proofs. The previous temporary-file monitoring
failures did not recur. Condition 99 (event 11, MUX2 A0 rise with A1 low and S
high, minimum slew/load) failed control refinement. The remaining 656 conditions
were not run. No candidate library or accuracy result exists.

The exact private terminal diagnostic is `control refinement maximum current
difference exceeds its inclusive budget`. It was inspected before copying and
contains no sensitive text or local absolute path. Offline replay of the nine
raw/diagnostic sets (calls 0891–0899) through unchanged production parsing,
reference validation, measurements, per-level controls and refinement reproduces
the same failure. The replay focused check passed (`focused-5bv4g9a2`); its
transient development test was removed by restoring the original file bytes.

Read-only exact union-of-knots raw comparison locates the failure in final
static controls 0897–0899. Successive full-window maxima are 1.382102 and
1.499088 microamps, exceeding the unchanged 1 microamp limit at physical
2.014677 ns. The preparation sequence switches A0 high at 1.8 ns and S high at
1.9 ns; analysis begins at 2 ns. The raw current at the disagreement is about
31.5–33.0 microamps. Initial control differences are below 0.000405 microamps.
A later diagnostic subwindow starting at 2.1 ns has final-control differences
below 0.000273 microamps. That subwindow does not replace the required full
window, excuse any original samples, or turn this failed attempt into a pass.

The saved evidence supports investigating preparation settling before the
analysis window. It does not establish that a changed preparation protocol or
numerical setup will pass a fresh run. No numerical pass limit was changed.
The complete archive retains all 900 raw traces in lossless deterministic gzip,
900 decks/proofs, all bound artifacts and the actual review/operator/identity
records. Summary SHA-256 is
`dc588e6390ffd0bfcdd989b96184c128d687174221cfe30de68c8a8677a939bc`.
The final SHA index seals all files except itself. This label and measured build
are consumed and immutable.

Next: resolve the preparation-versus-analysis timing issue in a separately
reviewed exact protocol/build, preserving full-window control comparisons and
all pass limits. No held-out reference, Task 10, R3, Docker, source provisioning
or final-4 work occurred.
