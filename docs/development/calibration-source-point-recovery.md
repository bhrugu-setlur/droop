# Source-point recovery amendment

The user authorized the reviewed two-arm amendment on October 9, 2026 after
being shown its exact contract and test scope: “why do you keep asking for my
approval, just do it”. This authorizes guarded implementation, checks and the
two fixed diagnostic arms after actual admission. Original proposal bytes are
preserved; its pre-approval status is historical, not an executable approval.

Contract SHA-256: `87835ff257e342cbab336f22697186cbb931086e2044067402cf2133ceed4baa`.
Matrix SHA-256: `f05bb987a9b73fd6414295c68f4fbc279adabfbc31ea58798749703acf46f522`.
Actual independent proposal review: `a6f5a52b07eb27d0a7cde05770dcd4a9924bff5509544b6a5a15f7457c6dd146`.

The exact profile identities select only two closed settings:

| Arm | MUX CHGTOL in every role/level | CLK auxiliary spacing |
| --- | --- | --- |
| mux-charge-half-clock-62p5fs | 4e-22 C | 62.5 fs |
| mux-charge-quarter-clock-125fs | 2e-22 C | 125 fs |

MUX VNTOL remains original; CLK VNTOL uses the earlier half setting. Clock
CHGTOL is 4e-20 C; ITL4 is 1,000,000. All physical corners, stimulus, Gear,
timestep levels, 19 ns origin, 10 ns preparation guard, current representation
and acceptance limits remain fixed. Only four coordinates are admitted:
28/3/0, 34/1/1, 34/2/1, 34/2/2; switching and both controls at three levels.
Every emitted deck must match the frozen 72-request matrix before native work.

Per arm: four workers, 120-second sleep-inclusive child bound, 1,800-second
whole-runner bound, 32 MiB raw, one million samples, 1 MiB streams/case/terminal
and 4 GiB storage. Free bytes must exceed 35,366,371,328; require AC/open lid.
At most 60 fresh calls; no prior reuse, retries, subset, resume or overrides.
Expected BLOCKED results are retained before advancing the ordered next arm;
identity, ownership, admission, total deadline or terminal failures stop it.
The session remains active through completion and evidence preservation.

A candidate requires one exact arm passing all four cases and all unchanged
gates. Qualification, full calibration and held-out measurements are outside
this amendment. New profiles remain forbidden on those broader routes.

## Simple Explanation

Try two small tests with tighter multiplexer precision and different redundant
clock input points. The user authorized these tests; every limit stays fixed.
