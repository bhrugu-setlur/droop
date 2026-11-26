#!/bin/bash
# Diagnostic: estimate 4's 12 map windows with every rough current doubled.
W=<droop worktree>
T=<cell-current-inputs checkout>/target/cpu-droop-20261110
T5=<cell-current-inputs checkout>/target/cpu-droop-step5-20261111
M=<cell-current-inputs checkout>/target/uneven-refined-acceptance-preparation-20261109-r1/candidate
R=$T5/estimate-4-rough-x2
cd $W/tools || { echo "no tools" > $R/FAILED; exit 1; }
CPU_DROOP_THREADS=6 python3 -B -m cpu_droop.step4_solve $T5/estimate-2/cpu_droop-solve $T/extract/vdd-grid.sp $R/events.json $M \
  $R/solve 1 --windows $(cat $T/top20-windows.txt) --tables $T5/estimate-4/tables > $R/solve.log 2>&1 || { echo solve > $R/FAILED; exit 1; }
date > $R/DONE
