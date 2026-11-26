#!/bin/bash
# Estimate 4 (estimate 3 plus follow-up 2's clkbuf_16, clkbuf_1 and mux4_2 tables: the 36-class set
# step 6 used): all 444 edges in six batches of 74 (each saves its result when done), then the 12 map
# windows at grid capacitance x1, x0.5 and x2. One model-loading process at a time; a finished batch
# is not run again. Per-event charges are composed afterwards (estimate 2's tools/compose_charges.py).
W=<droop worktree>
T=<cell-current-inputs checkout>/target/cpu-droop-20261110
T5=<cell-current-inputs checkout>/target/cpu-droop-step5-20261111
M=<cell-current-inputs checkout>/target/uneven-refined-acceptance-preparation-20261109-r1/candidate
E=$T5/estimate-4
B=$T5/estimate-2/cpu_droop-solve
fail() { echo "$1" > $E/FAILED; exit 1; }
cd $W/tools || fail "no tools folder"
solve() {  # name, windows, extra options
  [ -f $E/$1/solve.json ] && return 0
  rm -rf $E/$1
  CPU_DROOP_THREADS=6 python3 -B -m cpu_droop.step4_solve $B $T/extract/vdd-grid.sp $E/events.json $M \
    $E/$1 1 --windows $2 --tables $E/tables $3 > $E/$1.log 2>&1 || fail "$1"
  echo "$(date) $1 done" >> $E/progress.txt
}
for b in 0 1 2 3 4 5; do solve solve-batch-$b $(cat $E/batch-$b.txt); done
for s in 1 0.5 2; do solve solve-map-x$s $(cat $T/top20-windows.txt) "--capacitance-scale $s"; done
date > $E/ALL-DONE
