#!/bin/bash
# Estimate 6 (step 8): estimate 5 again on both rails with step 8's events (events-8: the rough ground
# rule that conserves charge, and the hot-spot tables for buf_4 and buf_12) and merged table sets.
# Per rail, all 444 edges in six batches of 74 (each saves its result when done), then the 12 map windows
# at grid capacitance x1, x0.5 and x2; then the squeeze bound and the traces of its 200 cells. One
# model-loading process at a time; a finished step is not run again.
W=<cell-current-inputs checkout>/.worktrees/cpu-droop
I=<cell-current-inputs checkout>/target
T=$I/cpu-droop-20261110
T7=$I/cpu-droop-step7-20261116
M=$I/uneven-refined-acceptance-preparation-20261109-r1/candidate
E=$I/cpu-droop-step8-20261125/estimate-6
X=$T7/extract
B=$I/cpu-droop-step6-20261112/cpu_droop-step6
fail() { echo "$1" > $E/FAILED; exit 1; }
cd $W/tools || fail "no tools folder"
solve() {  # name, grid, events, tables, windows, extra options
  [ -f $E/$1/solve.json ] && return 0
  rm -rf $E/$1
  CPU_DROOP_THREADS=6 python3 -B -m cpu_droop.step4_solve $B $2 $3 $M $E/$1 1 --windows $5 --tables $4 $6 \
    > $E/$1.log 2>&1 || fail "$1"
  echo "$(date) $1 done" >> $E/progress.txt
}
for rail in vss vdd; do
  G=$X/$rail-grid.sp
  if [ $rail = vss ]; then V=$E/events-vss.json; else V=$E/events.json; fi
  for b in 0 1 2 3 4 5; do solve $rail-batch-$b $G $V $E/tables-$rail $(cat $E/batch-$b.txt); done
  for s in 1 0.5 2; do solve $rail-map-x$s $G $V $E/tables-$rail $(cat $T/top20-windows.txt) "--capacitance-scale $s"; done
done
if [ ! -f $E/squeeze/bound.json ]; then
  rm -rf $E/squeeze
  python3 -B -m cpu_droop.step7_squeeze bound $X $E/vdd-map-x1 $E/vss-map-x1 $E/squeeze > $E/squeeze-bound.log 2>&1 \
    || fail bound
fi
CPU_DROOP_TRACE_NODES=$E/squeeze/vss-nodes.json solve vss-trace $X/vss-grid.sp $E/events-vss.json $E/tables-vss \
  $(cat $T/top20-windows.txt)
CPU_DROOP_TRACE_NODES=$E/squeeze/vdd-nodes.json solve vdd-trace $X/vdd-grid.sp $E/events.json $E/tables-vdd \
  $(cat $T/top20-windows.txt)
date > $E/ALL-DONE
