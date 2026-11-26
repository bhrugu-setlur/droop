# Fixed coordinate-specific clock truncation comparison

D33 is a new numerical recipe under the user's continuing instruction to reach
full calibration. It does not reinterpret D31 or D32. D31's clock TRTOL 0.5
completed 22 passing conditions, including 34/1/1, before switching 34/2/6
timed out. D32's clock TRTOL 0.375 completed five passing conditions, including
34/2/6, before switching 34/1/1 timed out. These partial results motivate the
combination; they do not establish that it works.

Keep D31's recipe, with one fixed exception: switching event 34, slew index 2,
load index 6 uses TRTOL 0.375 at all three refinement levels. Clock controls
and every other clock switching condition retain TRTOL 0.5. EDF retains 0.5;
other cells retain 1. Only three decks change, and the other 906 must match D31
by coordinate. The control groups remain unchanged: 909 fresh calls, 363
distinct decks and zero aliases in this diagnostic.

Selection uses canonical case coordinates before execution. Deck rendering,
native option binding and saved replay must use that same fixed rule. Missing
coordinates, the wrong cell or role, coordinates outside this diagnostic and
invalid levels refuse. There is no selection based on a simulation's outcome.

Keep all 101 conditions. Test 34/1/1 first and 34/2/6 second, followed by the
three earlier priority conditions. Physical inputs, source points, timesteps,
CHGTOL, VNTOL, RELTOL and every accuracy gate remain fixed. Gear/default order
2, switching-only bypass 0, iteration caps of one million, four workers,
120-second children, 7,200 seconds overall and existing storage caps remain.
Observed order 2 is required without emitting maxord. No unique cause or timing
remedy is established by this hypothesis.

Retain and independently seal D32 before launch. A fresh complete 101-condition
pass, strict replay and independent evidence review are required before exact
promotion to the unchanged 690-condition qualification. Full calibration has
separate storage and admission requirements. This diagnostic authorizes no
held-out references or acceptance work.
