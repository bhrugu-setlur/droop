#!/bin/bash
# Step 8: Droop's VDD and VSS predictions for a prepared block's edges (one model process at a time).
# Usage: [TABLES_VDD=DIR TABLES_VSS=DIR] block-solve.sh BLOCK_DIR EDGE... (tables default to estimate 5's)
I=<cell-current-inputs checkout>/target
W=<cell-current-inputs checkout>/.worktrees/cpu-droop
T7=$I/cpu-droop-step7-20261116
B=$I/cpu-droop-step6-20261112/cpu_droop-step6
M=$I/uneven-refined-acceptance-preparation-20261109-r1/candidate
O=$1; shift
TV=${TABLES_VDD:-$T7/estimate-5/tables-vdd}
TS=${TABLES_VSS:-$T7/estimate-5/tables-vss}
cd $W/tools || exit 1
for e in "$@"; do
  CPU_DROOP_TRACE_NODES=$O/nodes.json python3 -B -m cpu_droop.step4_solve $B $O/grid.sp $O/$e/droop-events.json $M \
    $O/$e/droop-solve 1 --tables $TV > $O/$e/droop-solve.log 2>&1 || exit 1
  cp $O/$e/droop-solve/solve.json $O/$e/droop.json || exit 1
  CPU_DROOP_TRACE_NODES=$O/nodes-vss.json python3 -B -m cpu_droop.step4_solve $B $O/grid-vss.sp $O/$e/droop-events-vss.json $M \
    $O/$e/droop-vss-solve 1 --tables $TS > $O/$e/droop-vss-solve.log 2>&1 || exit 1
  cp $O/$e/droop-vss-solve/solve.json $O/$e/droop-vss.json || exit 1
done
