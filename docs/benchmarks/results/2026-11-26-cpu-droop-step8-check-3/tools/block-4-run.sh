#!/bin/bash
# Step 8 frozen block run (approved November 25, "full send"; council contract check November 26 ready, no blocker).
cd <cell-current-inputs checkout>/.worktrees/cpu-droop/tools || exit 1
T8=<cell-current-inputs checkout>/target/cpu-droop-step8-20261125
python3 -B -m cpu_droop.step6_block run $T8/block-4 > $T8/block-4-run.log 2>&1
echo $? > $T8/block-4-run.done
