<!-- Purpose: Defines the fixed middle-resolution clock integration diagnostic. -->

# Middle-resolution clock integration diagnostic

The continuing user instruction authorizes engineering toward a full calibration.
This diagnostic tests trapezoidal integration with explicit maximum order2 only
at clock-switching level1. Clock-switching levels0and2 useGear with explicit
order2; controls and other cells retainGear/defaultorder2. All iteration caps
remain1000000 and clock-switching bypass remains0.

D29returned the previously blocked34/1/6middle call,but its first fine clock call
timed out and a coarse35/0/2trace failed the original settling limit. Those
partial observations establish no complete condition or unique cause. The new
combination remains unproven. Compared with D29,196outer switching decks change
onlymethod=trap tomethod=gear;713decks are identical. No invocation is reused.

The [contract](../../fixtures/cell-current/full51-clock-middle-trapezoidal-grid-approved-contract.json),
[profile](../../fixtures/cell-current/reference-profile-r2-full51-clock-middle-trapezoidal-grid.json)
and [matrix](../../fixtures/cell-current/full51-clock-middle-trapezoidal-grid-deck-matrix.json)
freeze101conditions/909fresh calls/363distinct decks,four workers,120-second
children,7200seconds total and64GiB reservation. Physical inputs,timesteps,
solving tolerances,accuracy gates and the690-condition qualification inventory
stay fixed. AC/openlid and more than80GiB free are required. Final admission
requires the actual independent review,clean identified build and sealed prior
results. No retry,resume,override,full or held-out route is granted by this profile.

## Simple Explanation

Use the middle-resolution method that completed the blocked call,while testing
Gear again at the outer resolutions. Measurements must pass before promotion.
