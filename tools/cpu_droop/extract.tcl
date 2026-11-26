# Extracts what the CPU droop estimate needs from the routed CPU layout.
# Run inside the OpenROAD image with the cpu-design repository mounted
# read-only at /cpu and an empty output folder at /out (see tools/cpu-droop).
set P /OpenROAD-flow-scripts/flow/platforms/sky130hd
set D /cpu/openroad/work/results/sky130hd/cpu8/base
read_lef $P/lef/sky130_fd_sc_hd.tlef
read_lef $P/lef/sky130_fd_sc_hd_merged.lef
read_def $D/6_final.def
read_liberty $P/lib/sky130_fd_sc_hd__tt_025C_1v80.lib
read_sdc /cpu/openroad/constraint.sdc
source $P/setRC.tcl

# Wire resistance and capacitance from the platform's extraction rules.
define_process_corner -ext_model_index 0 X
extract_parasitics -ext_model_file $P/rcx_patterns.rules
write_spef /out/cpu.spef
read_spef /out/cpu.spef
set_propagated_clock [all_clocks]

# Every switching cell's pins: slew and latest arrival after the clock edge (ns).
set physical {fill decap tapvpwrvgnd diode}
set pins [open /out/pins.tsv w]
set insts [open /out/insts.tsv w]
puts $pins "pin\tcell\tdirection\tnet\tslew_rise_ns\tslew_fall_ns\tarrival_rise_ns\tarrival_fall_ns"
puts $insts "inst\tcell\tx_um\ty_um"
set block [ord::get_db_block]
set dbu [[[ord::get_db] getTech] getDbUnitsPerMicron]
set skipped 0
foreach cell [get_cells *] {
  # A few objects (tie cells' unused outputs) come back null; they never switch.
  if {$cell eq "NULL" || [catch {set master [get_property $cell ref_name]}]} {
    incr skipped
    puts "CPU_DROOP_SKIPPED_CELL $cell"
    continue
  }
  set kind [regsub {^sky130_fd_sc_hd__} $master {}]
  if {[lsearch -regexp $physical "^[regsub {_[0-9]+$} $kind {}]$"] >= 0} { continue }
  set name [get_full_name $cell]
  # Map the timing object to its layout instance directly; names can differ in escaping.
  set location [[sta::sta_to_db_inst $cell] getLocation]
  puts $insts "$name\t$master\t[expr {[lindex $location 0] / double($dbu)}]\t[expr {[lindex $location 1] / double($dbu)}]"
  foreach pin [get_pins -of_objects $cell] {
    # Tie cells can return a null pin object; they never switch.
    if {$pin eq "NULL" || [catch {set direction [get_property $pin direction]}]} { continue }
    set net [get_nets -quiet -of_objects $pin]
    # Unconnected pins (tie cells' unused outputs) have no net; the tool returns NULL.
    set net_name [expr {$net eq "" || $net eq "NULL" ? "" : [get_full_name $net]}]
    set values {}
    foreach prop {slew_max_rise slew_max_fall arrival_max_rise arrival_max_fall} {
      if {[catch {set v [get_property $pin $prop]}]} { set v "" }
      lappend values $v
    }
    puts $pins "[get_full_name $pin]\t$master\t$direction\t$net_name\t[join $values \t]"
  }
}
close $pins
close $insts
puts "CPU_DROOP_SKIPPED_CELLS $skipped"

# The VDD grid as a resistor network with each cell's attachment node.
set_pdnsim_net_voltage -net VDD -voltage 1.8
set_power_activity -global -activity 0.5
# The writer needs a solved grid (as fixture C did); the static currents it
# writes are replaced by the estimate's own currents.
# As in tools/export_fixture_c.tcl: filler and tap cells have no power entry,
# which makes the writer fail, so give them zero power explicitly.
foreach instance [$block getInsts] {
  set instance_name [$instance getName]
  if {[string match FILLER_* $instance_name] || [string match TAP_* $instance_name]} {
    set_pdnsim_inst_power -inst $instance_name -power 0.0
  }
}
analyze_power_grid -net VDD -source_type STRAPS -voltage_file /out/vdd-static.csv
write_pg_spice -net VDD -source_type STRAPS /out/vdd-grid.sp

# The VSS (ground) grid the same way, for step 7. Its supply points are at 0 V.
set_pdnsim_net_voltage -net VSS -voltage 0
analyze_power_grid -net VSS -source_type STRAPS -voltage_file /out/vss-static.csv
write_pg_spice -net VSS -source_type STRAPS /out/vss-grid.sp
puts "CPU_DROOP_EXTRACT_DONE"
