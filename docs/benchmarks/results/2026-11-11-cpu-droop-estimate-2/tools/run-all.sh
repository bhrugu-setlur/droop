#!/bin/bash
# As run, with local paths replaced: CHECKOUT is the cell-current-inputs checkout, WORKTREE the cpu-droop worktree.
# Estimate 2: all 444 edges in six batches of 74 (each saves its result when done), the 12 map
# windows at grid capacitance x1, x0.5 and x2 (the windows estimate 1 used), then every event's
# charge. One model-loading process at a time; a finished batch is not run again.
W=$WORKTREE
T=$CHECKOUT/target/cpu-droop-20261110
T5=$CHECKOUT/target/cpu-droop-step5-20261111
M=$CHECKOUT/target/uneven-refined-acceptance-preparation-20261109-r1/candidate
E=$T5/estimate-2
B=$E/cpu_droop-solve
fail() { echo "$1" > $E/FAILED; exit 1; }
cd $W/tools || fail "no tools folder"
solve() {  # name, windows, extra options
  [ -f $E/$1/solve.json ] && return 0
  rm -rf $E/$1
  CPU_DROOP_THREADS=6 python3 -B -m cpu_droop.step4_solve $B $T/extract/vdd-grid.sp $E/events.json $M \
    $E/$1 1 --windows $2 --tables $T5/build-3/tables $3 > $E/$1.log 2>&1 || fail "$1"
  echo "$(date) $1 done" >> $E/progress.txt
}
for b in 0 1 2 3 4 5; do solve solve-batch-$b $(cat $E/batch-$b.txt); done
for s in 1 0.5 2; do solve solve-map-x$s $(cat $T/top20-windows.txt) "--capacitance-scale $s"; done
if [ ! -f $E/charges.json ]; then
  $E/cpu_droop-charges charges $E/events.json $M $E/charges.json $T5/build-3/tables > $E/charges.log 2>&1 || fail charges
fi
date > $E/ALL-DONE
