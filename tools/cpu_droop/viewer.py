"""Droop viewer: one self-contained HTML page for a whole-chip estimate.

Usage: python3 -B -m cpu_droop.viewer EXTRACT_DIR ESTIMATE_DIR OUT_HTML [--title TEXT] [--notes NOTES_JSON]

Reads the estimate's batch solves (every grid node's largest VDD dip and VSS
bounce over all edges), the map-edge solves (vdd-map-x1, vss-map-x1), its
squeeze bound and squeeze (step7_squeeze) and the traced map edges (vdd-trace,
vss-trace), and writes a page with a chip map
(each square coloured by the largest dip, bounce or dip-plus-bounce of the
cells in it), the worst spots, and each traced cell's dip, bounce and squeeze
over time on every map edge. The page needs no network and no server.

NOTES_JSON (optional) is {"facts": [...], "checks": [{"name", "result", "href"}],
"limits": [...]}: short plain sentences shown under the map.
"""

import base64
import json
import math
import os
import sys

import numpy as np

from .step4_events import read_sinks, read_tsv

PREFIX = 'sky130_fd_sc_hd__'
RAIL_V = 1.8
SAMPLE_PS = 5                 # stored trace resolution (the solves step 1 ps)
SOLVER_FLOOR_V = 1e-6         # cpu_droop leaves out per-node maxima at or below this
QUIET_SHARE, QUIET_V = 0.005, 2e-6  # a trace's stored span: where |value| exceeds both
UV = 1e6                      # stored unit: microvolts (int16 holds up to 32.7 mV)
TEMPLATE = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'viewer.html')


def load(path):
    with open(path) as handle:
        return json.load(handle)


def batch_dirs(estimate, rail):
    names = sorted(name for name in os.listdir(estimate) if name.startswith(f'{rail}-batch-')
                   and os.path.exists(os.path.join(estimate, name, 'solve.json')))
    if not names:
        raise SystemExit(f'{estimate}: no {rail}-batch-*/solve.json')
    return [os.path.join(estimate, name) for name in names]


WINDOW_PS = 10_000  # every solve the page reads covers the same 10 ns after its clock edge


def check_step(solve, what):
    if solve.get('step_ps') != 1:
        raise SystemExit(f'{what}: step {solve.get("step_ps")} ps; the viewer reads 1 ps solves')
    if solve.get('window_ps') != WINDOW_PS:
        raise SystemExit(f'{what}: window {solve.get("window_ps")} ps, not {WINDOW_PS} ps')
    names = [window['name'] for window in solve['windows']]
    if len(names) != len(set(names)):
        raise SystemExit(f'{what}: an edge appears twice')


def node_maxima(estimate, rail):
    """{node: largest droop (V) over every edge}, the batches' per-node maxima combined, and the
    sorted edge names (each in one batch only)."""
    largest, edges = {}, []
    for folder in batch_dirs(estimate, rail):
        solve = load(os.path.join(folder, 'solve.json'))
        check_step(solve, folder)
        edges += [window['name'] for window in solve['windows']]
        for node, value in solve['node_max_droop_v'].items():
            if value > largest.get(node, -1.0):
                largest[node] = value
    if len(edges) != len(set(edges)):
        raise SystemExit(f'{estimate}: an edge is in more than one {rail} batch')
    return largest, sorted(edges)


def map_maxima(estimate, rail):
    """{node: largest droop (V) over the map edges} from the RAIL-map-x1 solve, and its edge names."""
    solve = load(os.path.join(estimate, f'{rail}-map-x1', 'solve.json'))
    check_step(solve, f'{rail}-map-x1')
    return solve['node_max_droop_v'], sorted(window['name'] for window in solve['windows'])


def span(values, peak):
    """(first, last) sample of a trace where it is not quiet, or None."""
    loud = np.nonzero(np.abs(values) > max(QUIET_SHARE * peak, QUIET_V))[0]
    return (int(loud[0]), int(loud[-1])) if len(loud) else None


def pack_traces(cells, vdd_trace, vss_trace, edges):
    """Int16 microvolt samples every SAMPLE_PS of each traced cell's dip and bounce per map edge,
    and an index [[edge, start sample, dip offset, bounce offset, length], ...] per traced cell."""
    for solve, what in ((vdd_trace, 'vdd-trace'), (vss_trace, 'vss-trace')):
        check_step(solve, what)
    vdd = {w['name']: w['traces_v'] for w in vdd_trace['windows']}
    vss = {w['name']: w['traces_v'] for w in vss_trace['windows']}
    samples = vdd_trace['window_ps'] + 1
    chunks, offset, index = [], 0, []
    for cell in cells:
        rows = []
        for e, edge in enumerate(edges):
            if cell['vdd_node'] not in vdd.get(edge, {}) or cell['vss_node'] not in vss.get(edge, {}):
                raise SystemExit(f'{cell["instance"]}: no trace on {edge}')
            dip_v, bounce_v = vdd[edge][cell['vdd_node']], vss[edge][cell['vss_node']]
            if len(dip_v) != samples or len(bounce_v) != samples:
                raise SystemExit(f'{cell["instance"]} {edge}: traces of {len(dip_v)} and {len(bounce_v)} '
                                 f'samples, not {samples}')
            dip = RAIL_V - np.asarray(dip_v)[::SAMPLE_PS]
            bounce = -np.asarray(bounce_v)[::SAMPLE_PS]
            peak = max(float(np.max(np.abs(dip))), float(np.max(np.abs(bounce))), 0.0)
            spans = [s for s in (span(dip, peak), span(bounce, peak)) if s]
            first = min(s[0] for s in spans) if spans else 0
            last = max(s[1] for s in spans) if spans else 0
            first, last = max(first - 1, 0), min(last + 1, len(dip) - 1)
            for values in (dip, bounce):
                part = np.round(values[first:last + 1] * UV)
                if np.max(np.abs(part)) > 32767:
                    raise SystemExit(f'{cell["instance"]} {edge}: a value is beyond 32.7 mV')
                chunks.append(part.astype('<i2'))
            length = last - first + 1
            rows.append([e, first, offset, offset + length, length])
            offset += 2 * length
        index.append(rows)
    blob = np.concatenate(chunks).tobytes() if chunks else b''
    return base64.b64encode(blob).decode('ascii'), index


def build(extract, estimate, title, notes):
    cells = [(row['inst'], row['cell'], float(row['x_um']), float(row['y_um']))
             for row in read_tsv(os.path.join(extract, 'insts.tsv'))]
    vpwr = read_sinks(os.path.join(extract, 'vdd-grid.sp'), 'VPWR')
    vgnd = read_sinks(os.path.join(extract, 'vss-grid.sp'), 'VGND')
    dip, vdd_edges = node_maxima(estimate, 'vdd')
    bounce, vss_edges = node_maxima(estimate, 'vss')
    if vdd_edges != vss_edges:
        raise SystemExit(f'the VDD batches cover {len(vdd_edges)} edges, the VSS batches {len(vss_edges)}, '
                         'or other edges')
    squeeze = load(os.path.join(estimate, 'squeeze', 'squeeze.json'))
    bound = load(os.path.join(estimate, 'squeeze', 'bound.json'))
    edges = sorted(squeeze['windows'])
    # The traced cells were chosen by dip plus bounce over the map edges (step7_squeeze bound).
    dip_map, dip_map_edges = map_maxima(estimate, 'vdd')
    bounce_map, bounce_map_edges = map_maxima(estimate, 'vss')
    if dip_map_edges != edges or bounce_map_edges != edges:
        raise SystemExit('the map solves cover other edges than the squeeze traces')
    if not set(edges) <= set(vdd_edges):
        raise SystemExit('the traced edges are not all among the batch edges')
    traced = {row['instance']: row for row in squeeze['cells']}
    by_name = {row['instance']: row for row in bound['top']}
    types, type_index = [], {}
    columns = {'name': [], 'type': [], 'x': [], 'y': [], 'dip': [], 'bounce': [], 'map_bound': [], 'traced': []}
    traced_cells = []
    for instance, cell, x, y in cells:
        if instance not in vpwr or instance not in vgnd:
            continue  # fill, tap and other cells without both supply pins on the grids
        short = cell[len(PREFIX):] if cell.startswith(PREFIX) else cell
        if short not in type_index:
            type_index[short] = len(types)
            types.append(short)
        columns['name'].append(instance)
        columns['type'].append(type_index[short])
        columns['x'].append(round(x, 2))
        columns['y'].append(round(y, 2))
        # Worst values round up to the microvolt, and a node the solver left out counts at its floor,
        # so every sum the page shows as a cap stays one.
        columns['dip'].append(math.ceil(dip.get(vpwr[instance], SOLVER_FLOOR_V) * UV - 1e-9))
        columns['bounce'].append(math.ceil(bounce.get(vgnd[instance], SOLVER_FLOOR_V) * UV - 1e-9))
        columns['map_bound'].append(math.ceil((dip_map.get(vpwr[instance], SOLVER_FLOOR_V)
                                               + bounce_map.get(vgnd[instance], SOLVER_FLOOR_V)) * UV - 1e-9))
        if instance in traced:
            row = traced[instance]
            if instance not in by_name:
                raise SystemExit(f'{instance}: traced but not in the squeeze bound\'s cells')
            columns['traced'].append(len(traced_cells))
            traced_cells.append({'instance': instance, 'vdd_node': by_name[instance]['vdd_node'],
                                 'vss_node': by_name[instance]['vss_node'],
                                 'squeeze_mv': round(row['squeeze_mv'], 4), 'edge': row['edge'],
                                 'time_ps': row['time_ps'],
                                 'windows': {k: {'squeeze_mv': round(v['squeeze_mv'], 4), 'time_ps': v['time_ps'],
                                                 'dip_then_mv': round(v['dip_mv_then'], 4),
                                                 'bounce_then_mv': round(v['bounce_mv_then'], 4)}
                                             for k, v in row['windows'].items()}})
        else:
            columns['traced'].append(-1)
    missing = sorted(set(traced) - {c['instance'] for c in traced_cells})
    if missing:
        raise SystemExit(f'traced cells not on both grids: {missing[:5]}')
    blob, index = pack_traces(traced_cells, load(os.path.join(estimate, 'vdd-trace', 'solve.json')),
                              load(os.path.join(estimate, 'vss-trace', 'solve.json')), edges)
    for cell, rows in zip(traced_cells, index):
        cell['traces'] = rows
        del cell['vdd_node'], cell['vss_node']
    xs, ys = columns['x'], columns['y']
    data = {
        'title': title, 'edges_total': len(vdd_edges), 'map_edges': edges, 'sample_ps': SAMPLE_PS,
        'die_um': [0.0, 0.0, max(xs) + 10.0, max(ys) + 10.0],
        'types': types, 'cells': columns, 'traced': traced_cells, 'trace_blob': blob,
        'worst': {'dip': bound['worst_dip'], 'bounce': bound['worst_bounce'], 'squeeze': squeeze['worst'],
                  'largest_untraced_bound_mv': squeeze['largest_untraced_bound_mv']},
        'notes': notes or {},
    }
    with open(TEMPLATE) as handle:
        page = handle.read()
    page = page.replace('{{TITLE}}', title.replace('&', '&amp;').replace('<', '&lt;'))
    payload = json.dumps(data, separators=(',', ':')).replace('</', '<\\/')
    return page.replace('/*DATA*/null', payload)


def main(argv):
    if len(argv) < 4:
        print(__doc__)
        sys.exit(2)
    extract, estimate, out = argv[1:4]
    options = dict(zip(argv[4::2], argv[5::2]))
    notes = load(options['--notes']) if '--notes' in options else None
    page = build(extract, estimate, options.get('--title', 'Droop: chip supply droop'), notes)
    with open(out, 'x') as handle:
        handle.write(page)
    print(f'{out}: {len(page) / 1e6:.2f} MB')


if __name__ == '__main__':
    main(sys.argv)
