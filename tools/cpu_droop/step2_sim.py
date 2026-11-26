"""Step 2: simulate the CPU's gate netlist and check it against the design code.

Usage: python3 -B -m cpu_droop.step2_sim CPU_DESIGN_DIR LIBERTY OUT_DIR

Runs the same test bench twice with Icarus Verilog: on the design code (with
the instruction ROM read from program.mem) and on the routed gate netlist
(6_final.v with generated zero-delay cell models). Both runs print the CPU's
debug outputs 90 ns after every clock edge; they must match line for line.
The gate run also writes every net change to activity.vcd. OUT_DIR must not
exist. Clock: 100 ns, as in the CPU's timing constraint.

The data memory's page table (0xF0-0xFF) is set at simulation start in the
design code, as the FPGA build does at configuration; the chip has no such
initialization, so the gate run pre-loads the same 16 entries. All other
gate-level storage starts at 0.
"""

import hashlib
import json
import os
import re
import subprocess
import sys

from . import liberty, vmodels

NETLIST = 'openroad/work/results/sky130hd/cpu8/base/6_final.v'
DESIGN = ['cpu_top', 'mmu', 'tlb', 'datapath', 'cache_hierarchy', 'l1_cache', 'l2_cache', 'dmem', 'pc',
          'imem', 'control', 'reg_file', 'alu']
PERIOD_PS = 100_000
MAX_CYCLES = 500
EXTRA_CYCLES = 10

BENCH = r'''`timescale 1ps/1ps
module droop_tb;
  reg clk = 1'b0;
  reg rst = 1'b1;
  wire halt, debug_cpu_req, debug_cpu_we, debug_page_fault, debug_stall, debug_zero_flag;
  wire [7:0] debug_cpu_addr, debug_fault_va, debug_r0, debug_r1, debug_r2, debug_r3, pc_out;
  wire [15:0] debug_instr;
`ifdef GATE
  cpu_top dut (
`else
  cpu_top #(.MEM_FILE("PROGRAM")) dut (
`endif
    .clk(clk), .rst(rst), .halt(halt), .pc_out(pc_out), .debug_cpu_req(debug_cpu_req),
    .debug_cpu_we(debug_cpu_we), .debug_page_fault(debug_page_fault), .debug_stall(debug_stall),
    .debug_zero_flag(debug_zero_flag), .debug_cpu_addr(debug_cpu_addr), .debug_fault_va(debug_fault_va),
    .debug_instr(debug_instr), .debug_r0(debug_r0), .debug_r1(debug_r1), .debug_r2(debug_r2),
    .debug_r3(debug_r3));
  always #HALF clk = ~clk;
  integer cycle = 0;
  integer stop_at = -1;
  initial begin
`ifdef GATE
    #1;
PRELOAD
    $dumpfile("activity.vcd");
    $dumpvars(0, dut);
`endif
    repeat (2) @(posedge clk);
    #10000 rst = 1'b0;
  end
  always @(posedge clk) begin
    #90000;
    $display("TRACE %0d rst=%b pc=%h halt=%b fault=%b va=%h stall=%b z=%b req=%b we=%b addr=%h instr=%h r0=%h r1=%h r2=%h r3=%h",
             cycle, rst, pc_out, halt, debug_page_fault, debug_fault_va, debug_stall, debug_zero_flag,
             debug_cpu_req, debug_cpu_we, debug_cpu_addr, debug_instr, debug_r0, debug_r1, debug_r2, debug_r3);
    cycle = cycle + 1;
    if ((debug_page_fault || halt) && stop_at < 0) stop_at = cycle + EXTRA;
    if (cycle == stop_at || cycle >= MAXC) $finish;
  end
endmodule
'''


def sha256(path):
    with open(path, 'rb') as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def preload_lines():
    lines = []
    for entry in range(16):
        value = 0x80 | entry
        for bit in range(8):
            name = f'\\dmem_inst.mem[{0xF0 + entry}][{bit}]$_DFFE_PP_'
            lines.append(f"    dut.{name} .IQ = 1'b{(value >> bit) & 1};")
    return '\n'.join(lines)


def run(command, cwd, log):
    with open(os.path.join(cwd, log), 'x') as handle:
        result = subprocess.run(command, cwd=cwd, stdout=handle, stderr=subprocess.STDOUT, timeout=7200)
    if result.returncode != 0:
        raise SystemExit(f'{" ".join(command[:2])} failed; see {log}')


def traces(path):
    with open(path) as handle:
        return [line.strip() for line in handle if line.startswith('TRACE ')]


def main(argv):
    cpu, library_path, out = argv[1:4]
    os.mkdir(out)
    netlist = os.path.join(cpu, NETLIST)
    program = os.path.join(cpu, 'program.mem')
    with open(netlist) as handle:
        used = sorted(set(re.findall(r'^\s*(sky130_fd_sc_hd__\w+)\s+\S+\s*\(', handle.read(), re.M)))
    _, cells = liberty.load(library_path)
    vmodels.write_models(cells, used, os.path.join(out, 'cells.v'))
    bench = (BENCH.replace('PROGRAM', program).replace('HALF', str(PERIOD_PS // 2))
             .replace('EXTRA', str(EXTRA_CYCLES)).replace('MAXC', str(MAX_CYCLES))
             .replace('PRELOAD', preload_lines()))
    with open(os.path.join(out, 'bench.v'), 'x') as handle:
        handle.write(bench)
    design = [os.path.join(cpu, 'design', f'{name}.v') for name in DESIGN]
    run(['iverilog', '-g2012', '-o', 'design.vvp', 'bench.v'] + design, out, 'design-build.log')
    run(['vvp', '-n', 'design.vvp'], out, 'design-run.log')
    run(['iverilog', '-g2012', '-DGATE', '-o', 'gate.vvp', 'cells.v', netlist, 'bench.v'], out, 'gate-build.log')
    run(['vvp', '-n', 'gate.vvp'], out, 'gate-run.log')
    design_trace, gate_trace = traces(os.path.join(out, 'design-run.log')), traces(os.path.join(out, 'gate-run.log'))
    mismatches = [(a, b) for a, b in zip(design_trace, gate_trace) if a != b]
    record = {
        'format': 'droop-cpu-droop-step2-v1',
        'inputs': {'netlist_sha256': sha256(netlist), 'program_sha256': sha256(program),
                   'liberty_sha256': sha256(library_path),
                   'design_sha256': {name: sha256(path) for name, path in zip(DESIGN, design)}},
        'cell_types': len(used), 'period_ps': PERIOD_PS,
        'cycles': {'design': len(design_trace), 'gate': len(gate_trace)},
        'match': len(design_trace) == len(gate_trace) and not mismatches,
        'first_mismatch': mismatches[0] if mismatches else None,
        'final': gate_trace[-1] if gate_trace else None,
        'vcd_bytes': os.path.getsize(os.path.join(out, 'activity.vcd')),
    }
    with open(os.path.join(out, 'step2.json'), 'x') as handle:
        json.dump(record, handle, indent=1)
        handle.write('\n')
    print(json.dumps({key: record[key] for key in ('cell_types', 'cycles', 'match', 'first_mismatch', 'final', 'vcd_bytes')},
                     indent=1))
    if not record['match']:
        raise SystemExit('gate-level run does not match the design code')


if __name__ == '__main__':
    main(sys.argv)
