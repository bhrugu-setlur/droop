#!/bin/bash
# Estimate 6 after the solves: merge, per-event charges, both rails' reports, the squeeze. One process at a time.
set -e
W=<cell-current-inputs checkout>/.worktrees/cpu-droop
I=<cell-current-inputs checkout>/target
E=$I/cpu-droop-step8-20261125/estimate-6
E5=$I/cpu-droop-step7-20261116/estimate-5
X=$I/cpu-droop-step7-20261116/extract
cd $W/tools
for r in vdd vss; do
  [ -d $E/$r-final ] || python3 -B -m cpu_droop.step4_merge $E/$r-final $E/$r-map-x1 $(for b in 0 1 2 3 4 5; do echo $E/$r-batch-$b; done)
done
[ -f $E/charges.json ] || python3 -B $E/compose_charges.py $W/tools $E5/events.json $E5/charges.json $E/events.json $E/tables-vdd $E/charges.json > $E/charges.log
[ -f $E/charges-vss.json ] || python3 -B -m cpu_droop.step7_squeeze charges $E/events-vss.json $E/tables-vss $E/charges-vss.json > $E/charges-vss.log
[ -d $E/vdd-report ] || python3 -B -m cpu_droop.step4_report $X $E/events.json $E/charges.json $E/vdd-final $E/vdd-report \
  --sensitivity 0.5:$E/vdd-map-x0.5 --sensitivity 2:$E/vdd-map-x2 > $E/vdd-report.log
[ -d $E/vss-report ] || python3 -B -m cpu_droop.step4_report $X $E/events-vss.json $E/charges-vss.json $E/vss-final $E/vss-report \
  --sensitivity 0.5:$E/vss-map-x0.5 --sensitivity 2:$E/vss-map-x2 --rail vss > $E/vss-report.log
[ -f $E/squeeze/squeeze.json ] || python3 -B -m cpu_droop.step7_squeeze squeeze $E/squeeze $E/vdd-trace $E/vss-trace > $E/squeeze.log
# The branch's bound (a node the solver left out counts at 1 uV) on the same map solves, to compare the
# 200 traced cells; then estimate 5 against 6.
B8=<droop worktree>/tools
[ -d $E/squeeze-recheck ] || (cd $B8 && python3 -B -m cpu_droop.step7_squeeze bound $X $E/vdd-map-x1 $E/vss-map-x1 $E/squeeze-recheck > $E/squeeze-recheck.log)
[ -f $E/comparison.json ] || (cd $B8 && python3 -B $E/compare.py $B8 $X $E5 $E $E/squeeze-recheck $E/comparison.json > $E/comparison.log)
date > $E/POST-DONE
