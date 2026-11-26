# Native wall-time enforcement

Native child and attempt wall-time limits include host suspension. This corrects
the resource timer; it does not change any simulator setting, numerical gate,
input, grid, or timeout value.

On macOS use `CLOCK_MONOTONIC_RAW`, which Apple maps to
`mach_continuous_time`; on Linux use `CLOCK_BOOTTIME`. Both are nonsettable and
include system suspension. Clock errors and backwards readings block the run.
Native process execution on other platforms refuses rather than silently using
a sleep-excluding clock. Synthetic orchestration remains portable.

Sources: [Apple clock implementation](https://github.com/apple-oss-distributions/Libc/blob/main/gen/clock_gettime.c),
[Linux clock documentation](https://man7.org/linux/man-pages/man2/clock_gettime.2.html).

The parent and all workers retain one absolute attempt deadline. Each child is
capped to the remaining attempt time. After resume, an expired child is stopped
through the existing owned process-group cleanup. Final capture also checks
the child duration, and the final attempt check still prevents publication
after the total deadline. Cleanup ownership and the no-follow scratch anchor
are unchanged.

Every successful real R2 invocation proof retains
`native_process_wall_elapsed_ns`, measured from before child spawn through
observed completion, before separately bounded cleanup. Reused requests copy
that original child duration; they do not
claim a new native execution. Synthetic/legacy proofs may omit the field and
cannot establish this new timing evidence by their absence.

The October 8 qualification `preparation-qualification-20261008-r2-2` used the
old sleep-excluding timer. The Mac entered clamshell sleep during the run;
independent retained examples exceed the frozen 120-second child wall limit.
Preserve its original outputs and eventual terminal unchanged. Numerical
completion is separate from resource compliance, and this attempt cannot admit
full calibration. The actual private timing review and power observations are
retained in `target/long-preparation-precision-20261008` in the supervisor.

A replacement run needs a clean identified corrected build, actual independent
code/measurement review, frozen unused labels and provenance, a fixed one-case
probe, then a fresh 686-condition qualification with all original limits. Keep
the Mac powered and awake; closing the app is independent of closing its lid.
Only a resource-compliant, numerically passing, independently reviewed and
sealed qualification can permit the conditionally authorized full calibration.
