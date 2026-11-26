#!/bin/bash
# Step 8 held-out check: the frozen decks of held-out-1, once (approved November 25, "full send", after the
# council's contract check found nothing blocking).
cd <cell-current-inputs checkout>/.worktrees/cpu-droop/tools || exit 1
T8=<cell-current-inputs checkout>/target/cpu-droop-step8-20261125
python3 -B -m cell_char.run simulate $T8/held-out-1 --workers 4 > $T8/held-out-1-simulate.log 2>&1
echo $? > $T8/held-out-1-simulate.done
