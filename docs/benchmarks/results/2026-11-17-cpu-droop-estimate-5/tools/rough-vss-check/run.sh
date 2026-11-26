#!/bin/bash
# Diagnostic: estimate 5's 12 map windows on the ground grid with the rough ground pulses
# removed (x0) and doubled (x2), tracing the same 200 cells' VGND nodes as the squeeze.
W=<droop worktree>
T=<cell-current-inputs checkout>/target/cpu-droop-20261110
T6=<cell-current-inputs checkout>/target/cpu-droop-step6-20261112
T7=<cell-current-inputs checkout>/target/cpu-droop-step7-20261116
M=<cell-current-inputs checkout>/target/uneven-refined-acceptance-preparation-20261109-r1/candidate
E=$T7/estimate-5
R=$T7/rough-vss-check
cd $W/tools || { echo "no tools" > $R/FAILED; exit 1; }
for f in 0 2; do
  [ -f $R/solve-x$f/solve.json ] && continue
  rm -rf $R/solve-x$f
  [ -f $R/events-x$f.json ] || python3 -I -B $R/make-events.py $E/events-vss.json $R/events-x$f.json $f $(cat $T/top20-windows.txt) >> $R/run.log 2>&1 || { echo events > $R/FAILED; exit 1; }
  CPU_DROOP_TRACE_NODES=$E/squeeze-2/vss-nodes.json CPU_DROOP_THREADS=6 python3 -B -m cpu_droop.step4_solve $T6/cpu_droop-step6 \
    $T7/extract/vss-grid.sp $R/events-x$f.json $M $R/solve-x$f 1 --windows $(cat $T/top20-windows.txt) --tables $E/tables-vss \
    > $R/solve-x$f.log 2>&1 || { echo "solve x$f" > $R/FAILED; exit 1; }
  echo "$(date) x$f done" >> $R/run.log
done
find $W/tools -name __pycache__ -prune -exec rm -r {} +
date > $R/DONE
