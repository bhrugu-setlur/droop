"""Step 6: the block around the worst dip, solved by Droop and by transistor-level ngspice.

Design: docs/development/cpu-droop-step6-design.md. Run from the tools/ folder:

  python3 -B -m cpu_droop.step6_block prepare LIBERTY SOURCES_JSON EXTRACT_DIR STEP2_DIR EVENTS_JSON OUT_DIR
          --edges NAME[,NAME...] [--center X_UM,Y_UM] [--half UM] [--margin UM] [--ground GROUND_EVENTS_JSON]
  python3 -B -m cpu_droop.step6_block compare OUT_DIR EDGE [LEVEL_0_RAW LEVEL_1_RAW]
  python3 -B -m cpu_droop.step6_block freeze OUT_DIR --edges E[,E...] --calibration EDGE --commit SHA
          [--solver-sha256 HASH] [--ngspice NGSPICE_JSON] [--design PATH]
  python3 -B -m cpu_droop.step6_block run OUT_DIR       (the frozen edges, once, after approval)
  python3 -B -m cpu_droop.step6_block check OUT_DIR

`prepare` picks the block (active cells whose supply pin attaches to a grid
node within HALF of the centre), cuts the VDD grid to the block's node box
widened by MARGIN on each side (resistors leaving it are dropped, and only
parts connected to a supply point are kept), and for each edge writes:
  EDGE/droop-events.json  the block's events from EVENTS_JSON on the cut grid,
  EDGE/L0/deck.cir, EDGE/L1/deck.cir  the block's cells as transistor circuits on the
      same cut grid, inputs replaying the same changes (step4_events.replay) as
      linear ramps of full length slew / 0.6, outputs into their loads.
Flip-flops are first set to their recorded state (cell_char's preparation
recipe, every cell at once); the edge is at ORIGIN_S (10 ns).
`compare` reads Droop's node traces (EDGE/droop.json, from cpu_droop with
CPU_DROOP_TRACE_NODES=nodes.json) and ngspice's raw files, and writes the
node-by-node comparison.

Step 7 (--ground, the step 4 ground events file): the cells' VGND and VNB sit on
the VSS grid, cut and reduced the same way around the block's VGND nodes
(grid-vss.sp, nodes-vss.json; its supply points held at 0 V), instead of ideal
ground. Each edge also gets EDGE/droop-events-vss.json, and Droop's ground
traces go in EDGE/droop-vss.json (from cpu_droop on grid-vss.sp with
CPU_DROOP_TRACE_NODES=nodes-vss.json; the traced voltages are minus the
bounce, so the solver's "droop" there is the bounce). The comparison and the check then cover the VDD dip at every VPWR
node, the VSS bounce at every VGND node and the squeeze (dip plus bounce at
the same moment) of every cell, each against the same limits.
"""

import collections
import json
import os
import re
import shutil
import sys

import numpy as np

from cell_char import deck, raw
from . import liberty
from .step4_events import (HALF_PERIOD_PS, WINDOW_PS, read_sinks, read_spef_caps, read_tsv, read_vcd, replay)

RAIL_V = 1.8
# The block's edge comes at 10 ns (preparation moves end by 7 ns, checked), not the cell decks'
# 19 ns: the quiet stretch before the edge is most of a block run's cost.
ORIGIN_S = 10e-9
LAST_PREPARATION_S = 7e-9
STOP_S = ORIGIN_S + WINDOW_PS * 1e-12
INACTIVE = ('sky130_fd_sc_hd__fill', 'sky130_fd_sc_hd__tap', 'sky130_fd_sc_hd__decap', 'sky130_fd_sc_hd__diode')
# Simulator settings for the block. The cell decks' tolerances (made for single-cell currents to
# fractions of a femtocoulomb) would take days here; these suit millivolt droop. The step bound
# matters only in quiet stretches (error control sets the step wherever anything switches), and
# level 1 (ten times tighter tolerance, half the bound) must agree with level 0 within a tenth of
# every limit.
BLOCK_LEVELS = {0: {'reltol': 1e-5, 'step_s': 5e-12}, 1: {'reltol': 1e-6, 'step_s': 2.5e-12}}
# ngspice's iteration limit at one time step before it cuts the step and retries. The cell decks'
# 1,000,000 stalled the first frozen run's falling edge for days: at level 1 some of its steps do
# not settle, and each was retried a million times. It does not change what is accepted.
BLOCK_ITERATION_LIMIT = 100
# Limits proposed in the design (to be frozen with the run contract).
BLOCK_DIP_SHARE, NODE_DIP_SHARE, NODE_DIP_FLOOR_V, PEAK_TIME_S = 0.10, 0.10, 0.2e-3, 50e-12


def position(node):
    match = re.search(r'_(\d+)_(\d+)$', node)
    return (int(match.group(1)) / 1000.0, int(match.group(2)) / 1000.0) if match else None


def write_new(path, payload):
    with open(path, 'x') as handle:
        json.dump(payload, handle, indent=1)
        handle.write('\n')


def parse_options(args, known):
    """--name value pairs; refuses a name not in `known` (a misspelt option must not be dropped)."""
    if len(args) % 2:
        raise SystemExit(f'options come in --name value pairs: {args}')
    options = dict(zip(args[0::2], args[1::2]))
    unknown = sorted(set(options) - set(known))
    if unknown:
        raise SystemExit(f'unknown options {unknown}; expected {sorted(known)}')
    return options


def cut_grid(grid_path, box, keep):
    """(resistor lines, supply lines, nodes) of the grid inside `box`, connected to a supply point.

    Raises if any node in `keep` is lost.
    """
    (x0, x1), (y0, y1) = box

    def inside(node):
        where = position(node)
        return where is not None and x0 <= where[0] <= x1 and y0 <= where[1] <= y1

    resistors, supplies = [], []
    with open(grid_path) as handle:
        for line in handle:
            fields = line.split()
            if line.startswith('R') and inside(fields[1]) and inside(fields[2]):
                resistors.append(fields)
            elif line.startswith('V') and inside(fields[1]):
                supplies.append(fields)
    parent = {}

    def find(node):
        parent.setdefault(node, node)
        while parent[node] != node:
            parent[node] = parent[parent[node]]
            node = parent[node]
        return node

    for fields in resistors:
        parent[find(fields[1])] = find(fields[2])
    fed = {find(fields[1]) for fields in supplies}
    resistors = [fields for fields in resistors if find(fields[1]) in fed]
    supplies = [fields for fields in supplies if find(fields[1]) in fed]
    nodes = {node for fields in resistors for node in fields[1:3]} | {fields[1] for fields in supplies}
    lost = sorted(set(keep) - nodes)
    if lost:
        raise SystemExit(f'the cut grid loses block nodes: {lost[:5]}')
    return resistors, supplies, nodes


SUPPLY_NODE = 'Node_supply_0_0'  # an OpenROAD-style name, as the grid reader requires
GROUND_NODE = 'Node_ground_0_0'  # the reduced VSS grid's supply points, at 0 V
GROUND_PREFIX = 'gnd_'  # VSS node names in the block decks, kept apart from VDD's


def reduce_grid(resistors, supplies, keep, supply_node=SUPPLY_NODE):
    """Eliminate every node except `keep` from the cut grid, exactly.

    Only cell attachment nodes carry capacitance and only the block's are kept,
    so the other nodes are purely resistive and their elimination (a Schur
    complement of the conductance matrix) leaves an equivalent network: a
    conductance between each pair of kept nodes and from each to the ideal
    supply (all supply points are at the rail, so they merge into one node).
    Returns ([(node_a, node_b, ohms)], check) where check is the largest
    voltage difference between the reduced and the full grid for 1 mA drawn at
    every kept node in turn.
    """
    keep = sorted(keep)
    fixed = {fields[1] for fields in supplies}
    names = sorted({n for fields in resistors for n in fields[1:3]} - fixed - set(keep))
    index = {n: k for k, n in enumerate(keep + names)}
    size, kept = len(index), len(keep)
    g = np.zeros((size, size))
    to_supply = np.zeros(size)
    for _, a, b, value in resistors:
        conductance = 1.0 / float(value[2:])
        if a in fixed and b in fixed:
            continue
        if a in fixed or b in fixed:
            node = index[b if a in fixed else a]
            g[node, node] += conductance
            to_supply[node] += conductance
            continue
        i, j = index[a], index[b]
        g[i, i] += conductance
        g[j, j] += conductance
        g[i, j] -= conductance
        g[j, i] -= conductance
    gkk, gki, gii = g[:kept, :kept], g[:kept, kept:], g[kept:, kept:]
    solved = np.linalg.solve(gii, g[kept:, :kept])
    reduced = gkk - gki @ solved[:, :kept]
    reduced = (reduced + reduced.T) / 2
    supply = reduced.sum(axis=1)   # a row's total conductance to the supply (the grounded Laplacian's row sum)
    edges = []
    for i in range(kept):
        for j in range(i + 1, kept):
            if reduced[i, j] < 0:
                edges.append((keep[i], keep[j], -1.0 / reduced[i, j]))
        if supply[i] > 0:
            edges.append((keep[i], supply_node, 1.0 / supply[i]))
    # Check: drawing 1 mA at each kept node gives the same kept-node voltages.
    full = np.linalg.solve(g, -1e-3 * np.eye(size)[:, :kept])[:kept]
    small = np.linalg.solve(reduced, -1e-3 * np.eye(kept))
    return edges, float(np.max(np.abs(full - small)))


def state_at(cell, variables, edge_ps):
    """Inputs and stored bit just before an edge, for a cell with no change in that window."""
    def value_at(var):
        current = 'x'
        for when, _, new in variables.get(var, []):
            if when > edge_ps - 1:
                break
            current = new
        return current == '1'
    stored_var = cell.sequential[0][1].args[0] if cell.sequential else None
    return {pin: value_at(pin) for pin in cell.inputs}, (value_at(stored_var) if stored_var else None)


def expected_outputs(cell, state, stored, changes):
    """{output: (level before the edge, level after the window's changes)} from the Liberty functions."""
    def levels(inputs, bit):
        values = dict(inputs)
        if cell.sequential:
            group = cell.sequential[0][1]
            values[group.args[0]] = bit
            if len(group.args) > 1:
                values[group.args[1]] = not bit
        return {name: bool(liberty.evaluate(function, values)) for name, function in cell.function.items() if function}
    before = levels(state, stored)
    inputs, bit = dict(state), stored
    for _, pin, edge, _ in changes:
        after_inputs = {**inputs, pin: edge == 'rise'}
        if cell.sequential:
            bit = deck.next_stored(cell, inputs, after_inputs, bit)
        inputs = after_inputs
    after = levels(inputs, bit)
    return {name: (before[name], after[name]) for name in before}


def input_waveforms(cell, state, stored, changes):
    """PWL points per input: preparation to the pre-edge state, then the window's changes as ramps."""
    initial, moves = deck.preparation(cell, {'before': state, 'stored': stored})
    if moves and deck.FIRST_MOVE_S + (len(moves) - 1) * deck.MOVE_SPACING_S > LAST_PREPARATION_S + 1e-15:
        raise SystemExit(f'{cell.name}: {len(moves)} preparation moves do not end by {LAST_PREPARATION_S} s')
    points = {pin: [(0.0, RAIL_V if initial[pin] else 0.0)] for pin in sorted(cell.inputs)}
    for k, (pin, level) in enumerate(moves):
        end = deck.FIRST_MOVE_S + k * deck.MOVE_SPACING_S
        points[pin] += [(end - deck.MOVE_RAMP_S, points[pin][-1][1]), (end, RAIL_V if level else 0.0)]
    for start_ps, pin, edge, slew_ns in changes:
        full = max(slew_ns, 1e-3) * 1e-9 / deck.SLEW_FRACTION
        centre = ORIGIN_S + start_ps * 1e-12
        if centre - full / 2 <= points[pin][-1][0]:
            raise SystemExit(f'{cell.name}: input {pin} changes again before its last ramp ended')
        if centre + full / 2 >= STOP_S:
            raise SystemExit(f'{cell.name}: input {pin} ramp does not end before the window ends')
        points[pin] += [(centre - full / 2, points[pin][-1][1]), (centre + full / 2, RAIL_V if edge == 'rise' else 0.0)]
    for pin in points:
        points[pin].append((STOP_S, points[pin][-1][1]))
    return points


def block_deck(block, library, ports, includes, network, capacitance, loads, stimulus, level, ground=None):
    """The block's ngspice deck. `ground` ({'nodes': {instance: VSS node}, 'network', 'capacitance'})
    puts VGND and VNB on the reduced VSS grid instead of ideal ground (step 7)."""
    step = BLOCK_LEVELS[level]['step_s']
    title = ('* droop step 6 block: transistor-level cells on the reduced VDD grid' if ground is None else
             '* droop step 7 block: transistor-level cells on the reduced VDD and VSS grids')
    lines = [title, '.option scale=1.0u']
    lines += [f'.include "{path}"' for path in includes]
    lines += ['.temp 25',
              f'.option method=gear reltol={BLOCK_LEVELS[level]["reltol"]:g} abstol=1e-12 chgtol=1e-16 vntol=1e-6 trtol=1',
              f'.option itl4={BLOCK_ITERATION_LIMIT}', '.option klu']
    lines += [f'R{k} {a} {b} {ohms:.17e}' for k, (a, b, ohms) in enumerate(network)]
    lines.append(f'VSUP {SUPPLY_NODE} 0 DC {RAIL_V}')
    lines += [f'CG{k} {node} 0 {farads:.17e}' for k, (node, farads) in enumerate(sorted(capacitance.items()))]
    if ground is not None:
        g = GROUND_PREFIX
        lines += [f'RG{k} {g}{a} {g}{b} {ohms:.17e}' for k, (a, b, ohms) in enumerate(ground['network'])]
        lines.append(f'VGSUP {g}{GROUND_NODE} 0 DC 0')
        lines += [f'CGG{k} {g}{node} 0 {farads:.17e}'
                  for k, (node, farads) in enumerate(sorted(ground['capacitance'].items()))]
    # ngspice sees short generated names (u0, u1, ...); block.json maps them to instances.
    for number, (instance, node) in enumerate(sorted(block.items())):
        cell = library[instance_cells[instance]]
        name = f'u{number}'
        nodes = []
        for port in ports[cell.name]:
            if port in ('VPWR', 'VPB'):
                nodes.append(node)
            elif port in ('VGND', 'VNB'):
                nodes.append('0' if ground is None else GROUND_PREFIX + ground['nodes'][instance])
            elif port in cell.inputs:
                nodes.append(f'in_{name}_{port}')
            else:
                nodes.append(f'out_{name}_{port}')
        lines.append(f'X{name} {" ".join(nodes)} {cell.name}')
        for pin, points in stimulus[instance].items():
            pwl = ' '.join(f'{t:.17e} {v:.17e}' for t, v in points)
            lines.append(f'VIN_{name}_{pin} in_{name}_{pin} 0 PWL({pwl})')
        for output in sorted(cell.outputs):
            farads = loads[instance].get(output, 0.0) * 1e-12
            if farads > 0:
                lines.append(f'CL_{name}_{output} out_{name}_{output} 0 {farads:.17e}')
    outputs = [f'v(out_u{number}_{output.lower()})' for number, instance in enumerate(sorted(block))
               for output in sorted(library[instance_cells[instance]].outputs)]
    ground_saved = [] if ground is None else [f'v({GROUND_PREFIX}{node})' for node in sorted(set(ground['nodes'].values()))]
    saved = ' '.join(['time'] + [f'v({node})' for node in sorted(set(block.values()))] + ground_saved + outputs)
    lines += [f'.tran {step:.6e} {STOP_S:.6e} 0 {step:.6e}', '.control', 'set filetype=binary', 'run',
              f'write trace.raw {saved}', '.endc', '.end']
    return '\n'.join(lines) + '\n'


instance_cells = {}


def prepare(argv):
    from cell_char.run import load_sources
    library_path, sources_path, extract, step2, events_path, out = argv[:6]
    options = parse_options(argv[6:], {'--edges', '--center', '--half', '--margin', '--ground'})
    edges = options['--edges'].split(',')
    cx, cy = (float(v) for v in options.get('--center', '96.14,424.32').split(','))
    half, margin = float(options.get('--half', '40')), float(options.get('--margin', '80'))
    # Every staged model and netlist, and the Liberty file, must be the pinned version.
    sources = load_sources(sources_path)
    if sha256(library_path) != sources['liberty']['sha256']:
        raise SystemExit(f'{library_path}: not the Liberty file pinned in {sources_path}')
    _, library = liberty.load(library_path)
    instance_cells.update({row['inst']: row['cell'] for row in read_tsv(os.path.join(extract, 'insts.tsv'))})
    sinks = read_sinks(os.path.join(extract, 'vdd-grid.sp'))
    block = {inst: node for inst, node in sinks.items()
             if inst in instance_cells and not instance_cells[inst].startswith(INACTIVE)
             and abs(position(node)[0] - cx) <= half and abs(position(node)[1] - cy) <= half}
    xs = [position(n)[0] for n in block.values()]
    ys = [position(n)[1] for n in block.values()]
    box = ((min(xs) - margin, max(xs) + margin), (min(ys) - margin, max(ys) + margin))
    resistors, supplies, nodes = cut_grid(os.path.join(extract, 'vdd-grid.sp'), box, block.values())
    os.mkdir(out)
    with open(os.path.join(out, 'grid-cut.sp'), 'x') as handle:
        handle.write('* step 6 cut VDD grid (diagnostic)\n')
        handle.writelines(' '.join(fields) + '\n' for fields in resistors)
        handle.writelines(' '.join(fields) + '\n' for fields in supplies)
        handle.write('.END\n')
    network, reduction_check_v = reduce_grid(resistors, supplies, set(block.values()))
    with open(os.path.join(out, 'grid.sp'), 'x') as handle:
        handle.write('* step 6 VDD grid reduced exactly to the block nodes\n')
        handle.writelines(f'R{k} {a} {b} R={ohms:.17e}\n' for k, (a, b, ohms) in enumerate(network))
        handle.write(f'V0 {SUPPLY_NODE} 0 DC 1.800000\n.END\n')
    with open(events_path) as handle:
        events = json.load(handle)
    # Only the block's nodes keep their capacitance (both sides; see the design note).
    capacitance = {node: farads for node, farads in events['node_capacitance_f'].items() if node in set(block.values())}
    write_new(os.path.join(out, 'nodes.json'), sorted(set(block.values())))
    ground = ground_events = None
    if '--ground' in options:
        # Step 7: the same cells' VGND nodes on the VSS grid, cut and reduced the same way.
        vss_sinks = read_sinks(os.path.join(extract, 'vss-grid.sp'), 'VGND')
        missing = sorted(inst for inst in block if inst not in vss_sinks)
        if missing:
            raise SystemExit(f'block cells without a VGND attachment: {missing[:5]}')
        vss_nodes = {inst: vss_sinks[inst] for inst in block}
        # Ground events are picked by node, so no active cell outside the block may share a block VGND node.
        sharing = sorted(inst for inst, node in vss_sinks.items()
                         if inst not in block and node in set(vss_nodes.values()) and inst in instance_cells
                         and not instance_cells[inst].startswith(INACTIVE))
        if sharing:
            raise SystemExit(f'cells outside the block share its VGND nodes: {sharing[:5]}')
        gx = [position(n)[0] for n in vss_nodes.values()]
        gy = [position(n)[1] for n in vss_nodes.values()]
        ground_box = ((min(gx) - margin, max(gx) + margin), (min(gy) - margin, max(gy) + margin))
        g_resistors, g_supplies, g_nodes = cut_grid(os.path.join(extract, 'vss-grid.sp'), ground_box, vss_nodes.values())
        with open(os.path.join(out, 'grid-vss-cut.sp'), 'x') as handle:
            handle.write('* step 7 cut VSS grid (diagnostic)\n')
            handle.writelines(' '.join(fields) + '\n' for fields in g_resistors)
            handle.writelines(' '.join(fields) + '\n' for fields in g_supplies)
            handle.write('.END\n')
        g_network, g_check_v = reduce_grid(g_resistors, g_supplies, set(vss_nodes.values()), GROUND_NODE)
        with open(os.path.join(out, 'grid-vss.sp'), 'x') as handle:
            handle.write('* step 7 VSS grid reduced exactly to the block nodes\n')
            handle.writelines(f'R{k} {a} {b} R={ohms:.17e}\n' for k, (a, b, ohms) in enumerate(g_network))
            handle.write(f'V0 {GROUND_NODE} 0 DC 0.000000\n.END\n')
        with open(options['--ground']) as handle:
            ground_events = json.load(handle)
        if ground_events.get('rail') != 'vss':
            raise SystemExit(f'{options["--ground"]}: not a ground events file')
        g_capacitance = {node: farads for node, farads in ground_events['node_capacitance_f'].items()
                         if node in set(vss_nodes.values())}
        write_new(os.path.join(out, 'nodes-vss.json'), sorted(set(vss_nodes.values())))
        ground = {'nodes': vss_nodes, 'network': g_network, 'capacitance': g_capacitance,
                  'summary': {'box_um': ground_box, 'resistors': len(g_resistors), 'supply_points': len(g_supplies),
                              'nodes': len(g_nodes), 'reduced_resistors': len(g_network),
                              'reduction_check_v': g_check_v}}
    # Loads, timing rows and activity, as step4_events builds them.
    pins = {}
    for row in read_tsv(os.path.join(extract, 'pins.tsv')):
        instance, pin = row['pin'].rsplit('/', 1)
        pins[(instance, pin)] = row
    wire = read_spef_caps(os.path.join(extract, 'cpu.spef'))
    receivers = collections.defaultdict(float)
    for (instance, pin), row in pins.items():
        if row['direction'] == 'input' and row['net']:
            receivers[row['net']] += library[instance_cells[instance]].capacitance.get(pin, 0.0)
    net_load = {net: wire.get(net, 0.0) + receivers.get(net, 0.0) for net in set(wire) | set(receivers)}
    loads = {}
    for instance in block:
        cell = library[instance_cells[instance]]
        loads[instance] = {}
        for output in cell.outputs:
            row = pins.get((instance, output))
            loads[instance][output] = net_load.get(row['net'], 0.0) if row and row['net'] else 0.0
    activity = read_vcd(os.path.join(step2, 'activity.vcd'), set(block))
    # Sources staged next to the decks.
    staged = []
    for entry in sources['models'] + sources['companions']:
        target = os.path.join(out, 'sources', entry['stage'])
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copyfile(entry['abs'], target)
    # Decks run in EDGE/L0 and EDGE/L1, two levels below the staged sources.
    includes = [os.path.join('..', '..', 'sources', entry['stage']) for entry in sources['models']]
    ports = {}
    for name in sorted({instance_cells[inst] for inst in block}):
        entry = sources['cells'][name]
        target = os.path.join(out, 'sources', entry['stage'])
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copyfile(entry['abs'], target)
        includes.append(os.path.join('..', '..', 'sources', entry['stage']))
        with open(target) as handle:
            ports[name] = deck.subckt_ports(handle.read(), name)
        staged.append(name)
    counts = collections.Counter()
    summary = {'format': 'droop-step6-block-v1', 'center_um': [cx, cy], 'half_um': half, 'margin_um': margin,
               'box_um': box, 'cells': {f'u{k}': {'instance': inst, 'cell': instance_cells[inst], 'node': block[inst]}
                                        | ({'vss_node': ground['nodes'][inst]} if ground else {})
                                        for k, inst in enumerate(sorted(block))},
               'cell_types': dict(collections.Counter(instance_cells[i] for i in block)),
               'grid': {'resistors': len(resistors), 'supply_points': len(supplies), 'nodes': len(nodes),
                        'reduced_resistors': len(network), 'reduction_check_v': reduction_check_v},
               'edges': {}}
    if ground:
        summary['ground'] = ground['summary']
    for name in edges:
        window = next(w for w in events['windows'] if w['name'] == name)
        k = int(name.split('-')[1])
        edge_ps = k * HALF_PERIOD_PS
        folder = os.path.join(out, name)
        os.mkdir(folder)
        block_events = [e for e in window['events'] if e[0] in set(block.values())]
        write_new(os.path.join(folder, 'droop-events.json'), {
            'format': events['format'], 'step_ps': events['step_ps'], 'window_ps': events['window_ps'],
            'rail_v': events['rail_v'], 'node_capacitance_f': capacitance,
            **({'tables': events['tables']} if 'tables' in events else {}),
            'windows': [dict(window, events=block_events)]})
        if ground:
            vss = set(ground['nodes'].values())
            ground_window = next(w for w in ground_events['windows'] if w['name'] == name)
            ground_block_events = [e for e in ground_window['events'] if e[0] in vss]
            write_new(os.path.join(folder, 'droop-events-vss.json'), {
                'format': ground_events['format'], 'step_ps': ground_events['step_ps'],
                'window_ps': ground_events['window_ps'], 'rail_v': ground_events['rail_v'], 'rail': 'vss',
                'tables': ground_events['tables'], 'node_capacitance_f': ground['capacitance'],
                'windows': [dict(ground_window, events=ground_block_events)]})
        stimulus, expected, changes_count = {}, {}, 0
        for instance in block:
            cell = library[instance_cells[instance]]
            variables = activity.get(instance, {})
            found = None
            for w, e_ps, state, stored, changes in replay(cell, variables,
                                                          lambda pin, inst=instance: pins[(inst, pin)], counts):
                if w == k:
                    found = (state, stored, changes)
            if found is None:
                state, stored = state_at(cell, variables, edge_ps)
                found = (state, stored, [])
            changes_count += len(found[2])
            stimulus[instance] = input_waveforms(cell, *found)
            expected[instance] = expected_outputs(cell, *found)
        for level in (0, 1):
            os.mkdir(os.path.join(folder, f'L{level}'))
            with open(os.path.join(folder, f'L{level}', 'deck.cir'), 'x') as handle:
                handle.write(block_deck(block, library, ports, includes, network, capacitance, loads, stimulus,
                                        level, ground))
        write_new(os.path.join(folder, 'expected-outputs.json'),
                  {f'u{k}': expected[inst] for k, inst in enumerate(sorted(block))})
        summary['edges'][name] = {'input_changes': changes_count, 'droop_events': len(block_events),
                                  'event_kinds': dict(collections.Counter(e[2] for e in block_events))}
        if ground:
            summary['edges'][name]['ground_events'] = len(ground_block_events)
            summary['edges'][name]['ground_event_kinds'] = dict(collections.Counter(e[2] for e in ground_block_events))
    write_new(os.path.join(out, 'block.json'), summary)
    print(json.dumps({k: summary[k] for k in ('cell_types', 'grid', 'edges')}, indent=1))


DESIGN_LIMITS = {'block_dip_share': BLOCK_DIP_SHARE, 'node_dip_share': NODE_DIP_SHARE,
                 'node_dip_floor_v': NODE_DIP_FLOOR_V, 'peak_time_s': PEAK_TIME_S}


def compare_traces(reference, candidate, limits=DESIGN_LIMITS):
    """Node-by-node comparison of droop traces {node: (times_s, droop_v)} on a shared time grid."""
    nodes = sorted(reference)
    ref_peak = {n: float(np.max(reference[n][1])) for n in nodes}
    can_peak = {n: float(np.max(candidate[n][1])) for n in nodes}
    worst_ref = max(nodes, key=ref_peak.get)
    worst_can = max(nodes, key=can_peak.get)
    t_ref = float(reference[worst_ref][0][int(np.argmax(reference[worst_ref][1]))])
    t_can = float(candidate[worst_can][0][int(np.argmax(candidate[worst_can][1]))])
    block_share = limits['block_dip_share'] * ref_peak[worst_ref]
    block_ratio = abs(can_peak[worst_can] - ref_peak[worst_ref]) / block_share
    at_worst = abs(can_peak[worst_ref] - ref_peak[worst_ref]) / block_share
    node_ratios = {n: abs(can_peak[n] - ref_peak[n]) / max(limits['node_dip_share'] * ref_peak[n],
                                                             limits['node_dip_floor_v'])
                   for n in nodes}
    worst_node = max(node_ratios, key=node_ratios.get)
    waveform = max(float(np.max(np.abs(candidate[n][1] - reference[n][1]))) for n in nodes)
    return {'block_dip_v': [ref_peak[worst_ref], can_peak[worst_can]], 'worst_node': [worst_ref, worst_can],
            'peak_time_s': [t_ref, t_can],
            'ratios': {'block_dip': block_ratio, 'dip_at_reference_worst_node': at_worst if worst_ref != worst_can else 0.0,
                       'node_dip': node_ratios[worst_node], 'peak_time': abs(t_can - t_ref) / limits['peak_time_s']},
            'worst_node_dip_node': worst_node, 'largest_waveform_difference_v': waveform,
            'node_peaks_v': {n: [ref_peak[n], can_peak[n]] for n in nodes}}


def ngspice_traces(path, nodes):
    data = raw.read(path)
    times = ORIGIN_S + np.arange(WINDOW_PS + 1) * 1e-12
    return {n: (times - ORIGIN_S, RAIL_V - np.interp(times, data['time'], data[f'v({n.lower()})'])) for n in nodes}


def droop_traces(path, nodes, rail=RAIL_V):
    with open(path) as handle:
        window = json.load(handle)['windows'][0]
    times = np.arange(WINDOW_PS + 1) * 1e-12
    return {n: (times, rail - np.array(window['traces_v'][n])) for n in nodes}


def ngspice_bounce_traces(path, nodes):
    """Ground bounce (the VSS node's voltage) at each VGND node, on Droop's time grid."""
    data = raw.read(path)
    times = ORIGIN_S + np.arange(WINDOW_PS + 1) * 1e-12
    return {n: (times - ORIGIN_S, np.interp(times, data['time'], data[f'v({(GROUND_PREFIX + n).lower()})'])) for n in nodes}


def squeeze_traces(dip, bounce, cells):
    """{cell: (times, dip at its VPWR node + bounce at its VGND node)}."""
    return {name: (dip[cell['node']][0], dip[cell['node']][1] + bounce[cell['vss_node']][1])
            for name, cell in cells.items()}


def ground_comparisons(out, level_path, droop_folder, limits, reference_path=None):
    """Dip, bounce and squeeze of one level's ngspice trace against Droop (or, with
    `reference_path`, against another ngspice trace): {'dip', 'bounce', 'squeeze'}."""
    nodes, vss_nodes = read_json(os.path.join(out, 'nodes.json')), read_json(os.path.join(out, 'nodes-vss.json'))
    cells = read_json(os.path.join(out, 'block.json'))['cells']
    if reference_path is None:
        reference_dip, reference_bounce = ngspice_traces(level_path, nodes), ngspice_bounce_traces(level_path, vss_nodes)
        candidate_dip = droop_traces(os.path.join(droop_folder, 'droop.json'), nodes)
        candidate_bounce = droop_traces(os.path.join(droop_folder, 'droop-vss.json'), vss_nodes, rail=0.0)
    else:
        reference_dip = ngspice_traces(reference_path, nodes)
        reference_bounce = ngspice_bounce_traces(reference_path, vss_nodes)
        candidate_dip, candidate_bounce = ngspice_traces(level_path, nodes), ngspice_bounce_traces(level_path, vss_nodes)
    return {'dip': compare_traces(reference_dip, candidate_dip, limits),
            'bounce': compare_traces(reference_bounce, candidate_bounce, limits),
            'squeeze': compare_traces(squeeze_traces(reference_dip, reference_bounce, cells),
                                      squeeze_traces(candidate_dip, candidate_bounce, cells), limits)}


def worst_ratio(result):
    """The largest ratio of a comparison, or of every part of a ground comparison."""
    if 'ratios' in result:
        return max(result['ratios'].values())
    return max(max(part['ratios'].values()) for part in result.values())


def compare(argv):
    out, edge = argv[:2]
    with open(os.path.join(out, 'nodes.json')) as handle:
        nodes = json.load(handle)
    folder = os.path.join(out, edge)
    level0 = argv[2] if len(argv) > 2 else os.path.join(folder, 'L0', 'trace.raw')
    level1 = argv[3] if len(argv) > 3 else os.path.join(folder, 'L1', 'trace.raw')
    if os.path.exists(os.path.join(out, 'nodes-vss.json')):
        result = {'edge': edge, 'droop_vs_ngspice': ground_comparisons(out, level0, folder, DESIGN_LIMITS)}
        if os.path.exists(level1):
            result['ngspice_halved_step_vs_normal'] = ground_comparisons(out, level0, folder, DESIGN_LIMITS, level1)
        reference = ngspice_traces(level0, nodes)
        result['ngspice_dip_before_edge_v'] = max(float(reference[n][1][0]) for n in nodes)
        bounce = ngspice_bounce_traces(level0, read_json(os.path.join(out, 'nodes-vss.json')))
        result['ngspice_bounce_before_edge_v'] = max(float(trace[1][0]) for trace in bounce.values())
        write_new(os.path.join(folder, 'comparison.json'), result)
        for part, summary in result['droop_vs_ngspice'].items():
            print(edge, part, 'ngspice %.3f mV at %s, Droop %.3f mV at %s; ratios %s' % (
                summary['block_dip_v'][0] * 1e3, summary['worst_node'][0], summary['block_dip_v'][1] * 1e3,
                summary['worst_node'][1], {k: round(v, 3) for k, v in summary['ratios'].items()}))
        return
    reference = ngspice_traces(level0, nodes)
    result = {'edge': edge, 'droop_vs_ngspice': compare_traces(reference, droop_traces(os.path.join(folder, 'droop.json'), nodes))}
    if os.path.exists(level1):
        result['ngspice_halved_step_vs_normal'] = compare_traces(ngspice_traces(level1, nodes), reference)
    result['ngspice_dip_before_edge_v'] = max(float(reference[n][1][0]) for n in nodes)
    write_new(os.path.join(folder, 'comparison.json'), result)
    summary = result['droop_vs_ngspice']
    print(edge, 'ngspice %.3f mV at %s, Droop %.3f mV at %s; ratios %s' % (
        summary['block_dip_v'][0] * 1e3, summary['worst_node'][0], summary['block_dip_v'][1] * 1e3,
        summary['worst_node'][1], {k: round(v, 3) for k, v in summary['ratios'].items()}))


def sha256(path):
    import hashlib
    with open(path, 'rb') as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def read_json(path):
    with open(path) as handle:
        return json.load(handle)


def contract_files(out, edges):
    """Files the contract fingerprints: block, grid, nodes, every staged netlist and device model
    the decks include, and each frozen edge's decks, prediction, events and expected outputs
    (and, for a step 7 block, the VSS grid, nodes, ground prediction and ground events)."""
    ground = os.path.exists(os.path.join(out, 'nodes-vss.json'))
    files = ['block.json', 'grid.sp', 'grid-cut.sp', 'nodes.json']
    if ground:
        files += ['grid-vss.sp', 'grid-vss-cut.sp', 'nodes-vss.json']
    for root, _, names in sorted(os.walk(os.path.join(out, 'sources'))):
        files += sorted(os.path.relpath(os.path.join(root, name), out) for name in names)
    per_edge = ['L0/deck.cir', 'L1/deck.cir', 'droop.json', 'droop-events.json', 'expected-outputs.json']
    if ground:
        per_edge += ['droop-vss.json', 'droop-events-vss.json']
    return files + [f'{edge}/{name}' for edge in edges for name in per_edge]


def freeze(argv):
    """freeze OUT_DIR --edges E[,E...] --commit SHA --calibration EDGE: the run contract.

    Records the frozen edges' deck and prediction (droop.json) fingerprints,
    the block, grid and node lists, the solver binary, the limits and rules.
    Refuses if any frozen edge already has a simulator output.
    """
    out = argv[0]
    options = parse_options(argv[1:], {'--edges', '--commit', '--calibration', '--solver-sha256', '--ngspice',
                                       '--design'})
    edges = options['--edges'].split(',')
    for edge in edges:
        for level in ('L0', 'L1'):
            if os.listdir(os.path.join(out, edge, level)) != ['deck.cir']:
                raise SystemExit(f'{edge}/{level} is not untouched: a frozen edge must not have run')
    files = contract_files(out, edges)
    ground = os.path.exists(os.path.join(out, 'nodes-vss.json'))
    contract = {
        'format': 'droop-step6-contract-v1',
        'design': options.get('--design', 'docs/development/cpu-droop-step6-design.md'),
        'tool_commit': options['--commit'], 'calibration_edge': options['--calibration'], 'edges': edges,
        'sha256': {name: sha256(os.path.join(out, name)) for name in files},
        'solver_binary_sha256': options.get('--solver-sha256'),
        'ngspice': read_json(options['--ngspice']) if '--ngspice' in options else None,
        'levels': BLOCK_LEVELS,
        'limits': DESIGN_LIMITS,
        'rules': ['Each frozen edge runs once at levels 0 and 1 (no retries, no resume).',
                  'An edge is invalid if ngspice fails or its trace does not cover the whole deck (0 to 20 ns), '
                  'a cell output is not at its expected level 1 ns before the edge or at the end of the window, '
                  'or level 1 differs from level 0 by more than 0.1 of any limit.',
                  'A valid edge passes when every ratio of Droop against ngspice level 0 is at most 1.0.',
                  'Outcome: PASS if every edge is valid and passes; FAIL if any valid edge fails; otherwise INVALID.']}
    if ground:
        contract['ground'] = True
        contract['rules'].insert(2, 'With the ground grid, the limits apply separately to the VDD dip at every '
                                    'VPWR node, the VSS bounce at every VGND node and the squeeze (dip plus bounce '
                                    'at the same moment) of every cell, and so does the level-1 rule.')
    write_new(os.path.join(out, 'contract.json'), contract)
    print('contract', sha256(os.path.join(out, 'contract.json')))


def frozen_problems(out, contract):
    """Reasons the frozen folder may not be run or checked: changed files or another tool version."""
    from cell_char.run import tool_identity
    problems = [f'{name} differs from the contract' for name, digest in contract['sha256'].items()
                if sha256(os.path.join(out, name)) != digest]
    identity = tool_identity()
    if identity['commit'] != contract['tool_commit'] or not identity['tracked_files_clean']:
        problems.append(f'the tool is {identity}, not the clean commit {contract["tool_commit"]}')
    return problems


def trace_problems(folder, code):
    """An ngspice run that failed or whose trace does not cover the whole deck."""
    if code != 0:
        return [f'ngspice exit code {code}']
    path = os.path.join(folder, 'trace.raw')
    if not os.path.exists(path):
        return ['no trace']
    times = raw.read(path)['time']
    if times[0] > 0.0 or times[-1] < STOP_S * (1 - 1e-9):
        return [f'trace covers {times[0]:.3e} to {times[-1]:.3e} s, not 0 to {STOP_S:.3e} s']
    return []


def run_frozen(argv):
    """run OUT_DIR: run every frozen deck once (refuses a second start or another ngspice)."""
    import subprocess
    import time
    out = argv[0]
    contract = read_json(os.path.join(out, 'contract.json'))
    if os.path.exists(os.path.join(out, 'run-started.json')):
        raise SystemExit('the frozen block run has already started; it is not resumed')
    problems = frozen_problems(out, contract)
    problems += [f'{edge}/{level} is not untouched' for edge in contract['edges'] for level in ('L0', 'L1')
                 if os.listdir(os.path.join(out, edge, level)) != ['deck.cir']]
    if problems:
        raise SystemExit('; '.join(problems))
    from cell_char.run import ngspice_identity, tool_identity
    identity = ngspice_identity()
    if contract['ngspice'] and identity != contract['ngspice']:
        raise SystemExit('ngspice differs from the contract')
    started = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
    write_new(os.path.join(out, 'run-started.json'), {'started_utc': started, 'tool': tool_identity(),
                                                      'ngspice': identity})
    folders = [os.path.join(out, edge, level) for edge in contract['edges'] for level in ('L0', 'L1')]
    processes = []
    for folder in folders:
        log = open(os.path.join(folder, 'run.log'), 'x')
        processes.append((folder, log, subprocess.Popen(['ngspice', '-b', 'deck.cir'], cwd=folder,
                                                        stdout=log, stderr=subprocess.STDOUT)))
    codes = {}
    for folder, log, process in processes:
        codes[os.path.relpath(folder, out)] = process.wait()
        log.close()
    write_new(os.path.join(out, 'run.json'), {'started_utc': started,
                                              'ended_utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
                                              'return_codes': codes, 'tool': tool_identity()})
    print(codes)


def output_problems(folder, nodes, expected):
    """Cells whose outputs are not at the expected level before the edge and at the window's end."""
    data = raw.read(os.path.join(folder, 'trace.raw'))
    problems = []
    for name, outputs in expected.items():
        for output, (before, after) in outputs.items():
            v = data[f'v(out_{name}_{output.lower()})']
            for label, when, level in (('before', ORIGIN_S - 1e-9, before), ('after', STOP_S, after)):
                value = float(np.interp(when, data['time'], v))
                if (level and value < 1.6) or (not level and value > 0.2):
                    problems.append(f'{name} {output} {label}: {value:.3f} V, expected {"high" if level else "low"}')
    return problems


def check(argv):
    """check OUT_DIR: compare every frozen edge and write check-report.json."""
    out = argv[0]
    contract = read_json(os.path.join(out, 'contract.json'))
    if not os.path.exists(os.path.join(out, 'run.json')):
        raise SystemExit('the frozen run has not finished')
    problems = frozen_problems(out, contract)
    if problems:
        raise SystemExit('; '.join(problems))
    codes = read_json(os.path.join(out, 'run.json'))['return_codes']
    limits = contract['limits']
    nodes = read_json(os.path.join(out, 'nodes.json'))
    results = []
    for edge in contract['edges']:
        folder = os.path.join(out, edge)
        problems = [f'{level}: {p}' for level in ('L0', 'L1')
                    for p in trace_problems(os.path.join(folder, level), codes.get(f'{edge}/{level}'))]
        result = precision = None
        if not problems:
            expected = read_json(os.path.join(folder, 'expected-outputs.json'))
            for level in ('L0', 'L1'):
                problems += [f'{level}: {p}' for p in output_problems(os.path.join(folder, level), nodes, expected)]
        if not problems and contract.get('ground'):
            level0, level1 = os.path.join(folder, 'L0', 'trace.raw'), os.path.join(folder, 'L1', 'trace.raw')
            precision = ground_comparisons(out, level0, folder, limits, level1)
            if worst_ratio(precision) > 0.1:
                problems.append(f'levels differ: { {k: v["ratios"] for k, v in precision.items()} }')
            result = ground_comparisons(out, level0, folder, limits)
        elif not problems:
            reference = ngspice_traces(os.path.join(folder, 'L0', 'trace.raw'), nodes)
            precision = compare_traces(ngspice_traces(os.path.join(folder, 'L1', 'trace.raw'), nodes), reference,
                                       limits)
            if max(precision['ratios'].values()) > 0.1:
                problems.append(f'levels differ: {precision["ratios"]}')
            result = compare_traces(reference, droop_traces(os.path.join(folder, 'droop.json'), nodes), limits)
        status = 'invalid' if problems else ('pass' if worst_ratio(result) <= 1.0 else 'fail')
        precision_ratios = None
        if precision:
            precision_ratios = ({k: v['ratios'] for k, v in precision.items()} if contract.get('ground')
                                else precision['ratios'])
        results.append({'edge': edge, 'status': status, 'problems': problems,
                        'precision_ratios': precision_ratios, 'droop_vs_ngspice': result})
    statuses = [r['status'] for r in results]
    outcome = 'PASS' if all(s == 'pass' for s in statuses) else 'FAIL' if 'fail' in statuses else 'INVALID'
    from cell_char.run import tool_identity
    write_new(os.path.join(out, 'check-report.json'), {
        'format': 'droop-step6-check-v1', 'contract_sha256': sha256(os.path.join(out, 'contract.json')),
        'checked_by': tool_identity(), 'outcome': outcome, 'edges': results})
    print(outcome, [(r['edge'], r['status'], r['droop_vs_ngspice'] and round(worst_ratio(r['droop_vs_ngspice']), 3))
                    for r in results])


def main(argv):
    commands = {'prepare': prepare, 'compare': compare, 'freeze': freeze, 'run': run_frozen, 'check': check}
    if len(argv) < 2 or argv[1] not in commands:
        print(__doc__)
        sys.exit(2)
    commands[argv[1]](argv[2:])


if __name__ == '__main__':
    main(sys.argv)
