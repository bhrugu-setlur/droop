#!/bin/bash
# Step 8 frozen block run (approved November 25, "full send", after the council's contract check and the
# held-out PASS).
cd <cell-current-inputs checkout>/.worktrees/cpu-droop/tools || exit 1
T8=<cell-current-inputs checkout>/target/cpu-droop-step8-20261125
python3 -B -m cpu_droop.step6_block run $T8/block-3 > $T8/block-3-run.log 2>&1
echo $? > $T8/block-3-run.done
