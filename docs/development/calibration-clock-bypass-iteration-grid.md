# Clock switching bypass and iteration diagnostic

The user authorized continuing until full calibration starts. Preserve D21 and
D22 as stopped attempts. D21 reduced clock ITL4 alone and failed at ramp start.
D22 disabled device bypass for switching and passed two complete conditions,
34/1/4 and35/0/2, with strict saved-output replay. It stopped at34/1/6 switching
level1 after120.006569416seconds;99conditions remain incomplete. Neither result
establishes a unique cause or a full recipe pass.

This fixed hypothesis combines switching-only bypass0 with switching-only
ITL4=100000. Against D22,294clock switching decks change exactly the iteration
token;615other decks remain identical. Clock controls keep1000000 iterations.
Gear/default order2,clock CHGTOL4e-20/TRTOL0.25,EDF TRTOL0.5,others1,
RELTOL7.5e-7,physical inputs,source points,timesteps and accuracy gates stay fixed.
Pinned ngspice source shows the iteration ceiling triggering timestep backoff.
The combination remains unproven and may fail to converge.

The exact [profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-bypass-iteration-grid.json),
[contract](../../fixtures/cell-current/full51-clock-bypass-iteration-grid-approved-contract.json)
and [matrix](../../fixtures/cell-current/full51-clock-bypass-iteration-grid-deck-matrix.json)
freeze101conditions/909fresh calls/363distinct decks/zeroaliases. Priority order
remains34/1/4,34/1/6,35/0/2,34/1/1,then all remaining coordinates in their
original relative order. Only `full51-clock-bypass-iteration-grid-20261015-r2-1`
through `diagnose-full51-precision` is admitted.

Canonical cell and role determine both readbacks. Clock switching requires
observed ITL4=100000 and exactly one frontend bypass0;all other calls require
1000000 and no bypass readback. Missing/wrong/duplicate values,missing context,
held-out roles and broader routes refuse. The accepted frontend variable is
not direct internal CKTbypass or device-path observation. Legacy bytes and
serialized public contracts retain their meaning.

Bounds remain four workers,120-second children,two hours,64GiB reservation,
32MiB raw/one million samples,1MiB streams/cases,8MiB terminal,AC/open lid,
and80GiB free against40GiB estimated storage. No retry,resume,override or
cross-attempt reuse. Require checked code,a clean identified build,independent
implementation/native admission and bound sealed stopped D22 evidence. Only an
actual101pass,strict replay and independent evidence review may advance to the
unchanged690 qualification;storage/full admission follows a genuine690 pass.
This diagnostic approves no full run,model or held-out work. Specific parameter
approval by the user is not claimed.

## Simple Explanation

Keep the simulator shortcut off and let difficult clock-switching steps try a
smaller timestep sooner,under the same accuracy checks and time limits.
