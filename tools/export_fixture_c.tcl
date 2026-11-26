# Export the frozen fixture-C VDD network without changing its PDNSim solve.
#
# The Rust fixture-C harness invokes this through a generated single command
# file; that driver supplies this script's one output-directory argv element:
#   ./tools/openroad -no_init -exit <generated-driver.tcl>

proc fixture_c_export_fail {message} {
    puts stderr "FIXTURE_C_EXPORT_ERROR=$message"
    exit 1
}

if {$argc != 1} {
    fixture_c_export_fail "usage: export_fixture_c.tcl <output-directory>"
}

set tool_directory [file dirname [file normalize [info script]]]
set repository_root [file normalize [file join $tool_directory ..]]
set frozen_analysis [file normalize [file join $repository_root fixtures c_cpu analyze.tcl]]
set output_dir [file normalize [lindex $argv 0]]

if {![file exists $frozen_analysis]} {
    fixture_c_export_fail "missing frozen analysis: $frozen_analysis"
}
if {[file exists $output_dir] && ![file isdirectory $output_dir]} {
    fixture_c_export_fail "output path is not a directory: $output_dir"
}
file mkdir $output_dir

# The frozen script owns every input, operating point, and default analysis
# choice. Source it once to produce the baseline solve before the narrow writer
# workaround is applied.
puts "FIXTURE_C_PDNSIM_BASELINE_BEGIN=1"
if {[catch {source $frozen_analysis} source_error]} {
    fixture_c_export_fail "frozen analysis failed: $source_error"
}
puts "FIXTURE_C_PDNSIM_BASELINE_END=1"

if {![info exists OUT]} {
    fixture_c_export_fail "frozen analysis did not define OUT"
}
set frozen_baseline_csv [file join $OUT c_cpu_nodes.csv]
if {![file exists $frozen_baseline_csv]} {
    fixture_c_export_fail "frozen analysis did not produce: $frozen_baseline_csv"
}
file copy -force $frozen_baseline_csv $output_dir/pdnsim-baseline.csv
if {![file exists $output_dir/pdnsim-baseline.csv]} {
    fixture_c_export_fail "missing copied baseline CSV"
}

set database [ord::get_db]
if {$database eq ""} {
    fixture_c_export_fail "OpenDB database is unavailable"
}
set technology [$database getTech]
if {$technology eq ""} {
    fixture_c_export_fail "OpenDB technology is unavailable"
}
set dbu_per_micron [$technology getDbUnitsPerMicron]
if {![string is integer -strict $dbu_per_micron] || $dbu_per_micron <= 0} {
    fixture_c_export_fail "invalid OpenDB DBU-per-micron value: $dbu_per_micron"
}

set chip [$database getChip]
if {$chip eq ""} {
    fixture_c_export_fail "OpenDB chip is unavailable"
}
set block [$chip getBlock]
if {$block eq ""} {
    fixture_c_export_fail "OpenDB block is unavailable"
}

set matched_count 0
set matched_master_names {}
foreach instance [$block getInsts] {
    set instance_name [$instance getName]
    set master [$instance getMaster]
    if {$master eq ""} {
        fixture_c_export_fail "instance has no master: $instance_name"
    }
    set master_name [$master getName]
    set master_type [$master getType]
    set is_filler [string match "FILLER_*" $instance_name]
    set is_tap [string match "TAP_*" $instance_name]
    set is_spacer [expr {$master_type eq "CORE_SPACER"}]
    set is_welltap [expr {$master_type eq "CORE_WELLTAP"}]

    if {($is_filler || $is_spacer) && !($is_filler && $is_spacer)} {
        fixture_c_export_fail "FILLER_/CORE_SPACER mismatch: instance=$instance_name master=$master_name type=$master_type"
    }
    if {($is_tap || $is_welltap) && !($is_tap && $is_welltap)} {
        fixture_c_export_fail "TAP_/CORE_WELLTAP mismatch: instance=$instance_name master=$master_name type=$master_type"
    }
    if {$is_filler || $is_tap} {
        set_pdnsim_inst_power -inst $instance_name -power 0.0
        incr matched_count
        if {[lsearch -exact $matched_master_names $master_name] < 0} {
            lappend matched_master_names $master_name
        }
    }
}

if {$matched_count == 0} {
    fixture_c_export_fail "no physical filler or tap cells matched the frozen workaround"
}
puts "FIXTURE_C_MATCHED_PHYSICAL_CELL_COUNT=$matched_count"
foreach master_name [lsort -dictionary $matched_master_names] {
    puts "FIXTURE_C_MATCHED_MASTER=$master_name"
}
puts "FIXTURE_C_DBU_PER_MICRON=$dbu_per_micron"
puts "FIXTURE_C_ANALYSIS_CORNER=default"

puts "FIXTURE_C_PDNSIM_EXPORT_BEGIN=1"
if {[catch {
    analyze_power_grid -net VDD -source_type STRAPS \
        -voltage_file $output_dir/pdnsim-export.csv
} analysis_error]} {
    fixture_c_export_fail "workaround PDNSim analysis failed: $analysis_error"
}
puts "FIXTURE_C_PDNSIM_EXPORT_END=1"
if {![file exists $output_dir/pdnsim-export.csv]} {
    fixture_c_export_fail "missing workaround CSV"
}

if {[catch {
    write_pg_spice -net VDD -source_type STRAPS $output_dir/pdn.sp
} spice_error]} {
    fixture_c_export_fail "SPICE export failed: $spice_error"
}
if {![file exists $output_dir/pdn.sp]} {
    fixture_c_export_fail "missing SPICE export"
}

foreach required_output [list \
    $output_dir/pdnsim-baseline.csv \
    $output_dir/pdnsim-export.csv \
    $output_dir/pdn.sp] {
    if {[file size $required_output] <= 0} {
        fixture_c_export_fail "empty output: $required_output"
    }
}
puts "FIXTURE_C_EXPORT_COMPLETE=1"
