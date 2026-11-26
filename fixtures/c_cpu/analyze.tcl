# PowerScope fixture C - full cpu_top PDN, static reference from OpenROAD PDNSim.
# FROZEN 2026-08-20. Do not edit: this file is gate evidence.
#
# Run with the repository wrapper, from the repository root:
#     ./tools/openroad -no_init -exit < fixtures/c_cpu/analyze.tcl
#
# Declared synthetic operating point. The cpu-design SDC clocks this core at
# 10 MHz, where it dissipates 17.6 mW and the grid sags 72 uV -- below the 1 uV
# resolution of PDNSim's own node voltage file to any useful precision. The
# clock below is raised to 1 GHz purely to move the answer off that floor.
#
# This is NOT a claim that cpu_top closes timing at 1 GHz. It does not. The PDN
# is a linear resistive network, so scaling the load scales every node voltage
# by the same factor and leaves the PowerScope-vs-PDNSim comparison unchanged.
# The frequency is an input that sets current magnitude, nothing more.

set P /OpenROAD-flow-scripts/flow/platforms/sky130hd
set D /Users/bhrugusetlur/dev/cpu-design/openroad

read_lef $P/lef/sky130_fd_sc_hd.tlef
read_lef $P/lef/sky130_fd_sc_hd_merged.lef
read_def $D/work/results/sky130hd/cpu8/base/6_final.def
read_liberty $P/lib/sky130_fd_sc_hd__tt_025C_1v80.lib

# Layer sheet resistance and per-via resistance. The tech LEF does not carry
# via resistance; without this PDNSim aborts with "Resistance map contains
# invalid values". These same numbers are the input PowerScope's own extractor
# must use, or the two tools are not solving the same network.
source $P/setRC.tcl

create_clock -name core_clock -period 1.0 [get_ports clk]
set_power_activity -global -activity 0.5

# Create the output directory rather than assuming it exists: this script is
# frozen evidence and must run from a clean checkout.
set OUT /Users/bhrugusetlur/dev/powerscope/scratch
file mkdir $OUT

set_pdnsim_net_voltage -net VDD -voltage 1.8
check_power_grid -net VDD
analyze_power_grid -net VDD -source_type STRAPS \
    -voltage_file $OUT/c_cpu_nodes.csv
