#!/bin/bash
# Step 8 block calibration (diagnostic): both ngspice levels of edge-0261-rise, with timing.
O=<cell-current-inputs checkout>/target/cpu-droop-step8-20261125/block-1/edge-0261-rise
for level in L0 L1; do
  (cd $O/$level && /usr/bin/time -p ngspice -b deck.cir > run.log 2>&1; echo $? > exit-code) &
done
wait
date > <cell-current-inputs checkout>/target/cpu-droop-step8-20261125/block-1-calibration.done
