# Fifth checked R2 readiness attempt — BLOCKED

The user's explicit “Yes.” authorized one fifth attempt with at most 756 serial
children, 30 seconds per child, 22,680 seconds total and 16 GiB aggregate storage,
stopping at the first failure without retry. A fresh official issue observation
and exact source/input/tool/review/build checks preceded launch from clean commit
`93ba3878f8f58c5990136543a3e652fa8ceceded`.

`readiness-20260905-r2-5` finished **BLOCKED after 69.73 seconds**: **34 launched
children, 33 accepted invocation proofs**. The next invocation failed at event 3,
calibration final control, midpoint slew/load, level 0. It is the NAND2 final
static state with A and B high and output expected low. No retry or further
child launched. The label and both output prefixes are consumed. The runner
returned its defined exit status 0 after publishing BLOCKED; parent stderr is
empty.

The exact retained trace failure is `output voltage spread exceeds its settling
limit`. Input/output parsing and the diagnostic path reached the preparation
settling check. An offline audit of the unchanged raw file located the violation
in the prescribed absolute 3–4 ns preparation window: output falls from
0.03441581225388151 V to 0.00010887918758727122 V, a **34.3069330663 mV spread**
against the **1 mV limit**. The same spread also exceeds the 1 mV drift limit,
but spread is the first runtime rejection. Preparation of the final input ends
at about 1.9 ns, so the early window begins while the output is still settling.

For diagnosis only, the saved 5–6 ns interval has output spread
0.000335152532356 mV in that call. Across all 34 saved calls, the maximum output
spread in 5–6 ns is 0.00684512515781 mV; maximum source-current spread is
1.93916751607 nA. These observations motivate a separate proposed provisional
window amendment. They do not revise this attempt's verdict or constitute a
new accepted profile, complete-parser replay or simulator attempt.

`offline-settling-windows.json` records every call's original/later window
endpoints, extrema, spread and drift, with exact raw hashes. It uses linear
interpolation at boundaries plus every retained native sample in each window.
No raw value was changed, no numerical limit was loosened and no output was
accepted under the proposed window by this measured run.

The archive retains 34 exact deck/diagnostic sets, 34 losslessly compressed raw
files, 33 invocation proofs, the trace-failure record, terminal summary, actual
review/build identity, authorization, fresh issue responses and completion
records. `raw-identities.json` binds uncompressed raw bytes; `sha256.json` binds
all archived files. Proof hashes and gzip round trips were verified. Eleven
staged source files for the failed invocation remain in the original private
run directory and are indexed here; no cleanup was broadened.

The prior preparation fix worked past the earlier failure, and 33 individual
invocations passed. Full readiness, reference convergence and cell-current
accuracy remain unestablished. No sources were provisioned and no code, input
profile or limits changed during execution. No Docker, calibration, held-out
reference, Task 10 or final-4 run occurred. The unchanged two official issue
replies remain provenance leads, not exact-blob license confirmation.
