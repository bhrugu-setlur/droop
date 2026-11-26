# Fixed clock half-truncation and no-bypass comparison

D31 tests all 98 clock grid conditions plus three existing other-cell controls,
101 conditions and 909 fresh calls. The first four priority coordinates and all
accuracy and resource gates remain unchanged. This is a new hypothesis within
the authorized effort to start full calibration; it is not a passing result.

Relative to D22, only clock TRTOL changes from 0.25 to 0.5 in all three roles
and levels: 882 decks change and 27 other-cell decks remain identical. Gear,
default maximum order 2, all iteration caps of 1,000,000, switching-only bypass 0,
physical inputs, timesteps, CHGTOL, VNTOL and RELTOL are preserved. Native readback
must confirm order 2 even though no explicit order option is emitted.

Q10 at clock TRTOL 0.5 with default bypass passed 34/1/1 before timing out at
35/0/2 level 2. D22 at 0.25 with bypass disabled passed 34/1/4 and 35/0/2 before
34/1/6 level 1 timed out. Combining these settings remains unproven. D30's two
invalid complete cases, numerical settling failure and timeout remain evidence.

Missing invocation context, held-out roles and invalid levels refuse admission.
The fixed profile cannot launch broader routes. Four workers, 120-second child
limits, 7,200 seconds overall and the existing storage caps apply. Only an actual
101-case pass, strict replay and independent evidence review permit promotion
to the unchanged 690-case qualification. Full calibration still needs its own
storage and independent admission checks. No held-out work is authorized here.
