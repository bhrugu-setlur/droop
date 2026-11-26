# Fixed final charge-refinement diagnostic

Continue the same factor-of-two ladder for exactly two more charge levels:
3.125e-23 and 1.5625e-23 C, each at h62.5 and h31.25 fs, both conditions.
Eight invocations, predeclared before execution. Voltage tolerance, solver, inputs,
model, compact three-column recording and original resource bounds are unchanged.
Only CHGTOL differs from the reviewed compact diagnostic decks. The completed
baseline reproductions establish the runner/recording control; no new baseline
is needed for this unchanged harness. No official calibration or acceptance claim.

Motivation: 52's two preceding charge refinements individually pass the current
limit but do not yet show consistently shrinking changes. This fixed continuation
checks stability, not a search over arbitrary settings for a passing pair. Compare
consecutive charge levels and both timesteps with the unchanged production current
comparator, including jumps and unaligned charge. Do not infer full calibration
from component results. If stability remains unclear, retain that limitation;
no automatic further parameter search or estimator relaxation.
