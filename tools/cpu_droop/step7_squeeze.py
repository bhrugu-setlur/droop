"""Step 7: the squeeze each cell feels, its VDD dip plus its VSS bounce at the same moment.

Usage: python3 -B -m cpu_droop.step7_squeeze bound EXTRACT_DIR VDD_SOLVE_DIR VSS_SOLVE_DIR OUT_DIR [--cells N]
       python3 -B -m cpu_droop.step7_squeeze squeeze OUT_DIR VDD_TRACE_DIR VSS_TRACE_DIR
       python3 -B -m cpu_droop.step7_squeeze charges GROUND_EVENTS_JSON TABLES_DIR OUT_JSON

bound: for every cell attached to both grids, its largest dip (at its VPWR
node) and largest bounce (at its VGND node) over the solves' map windows, and
their sum, which bounds its squeeze from above (the two need not peak at the
same moment). A node the solver left out (at or below 1 uV) counts at
1 uV. Writes OUT_DIR/bound.json and, for the N cells with the largest
bound (default 200), the node lists to trace on each grid
(OUT_DIR/vdd-nodes.json, OUT_DIR/vss-nodes.json; cpu_droop's
CPU_DROOP_TRACE_NODES).

squeeze: from solves of the same windows run with those traces, each traced
cell's squeeze per window, max over time of (dip + bounce); writes
OUT_DIR/squeeze.json. The ground solve's "droop" is the bounce (its supply
points are at 0 V and the grid is linear), so both rails' traces are read as
rail minus voltage.

charges: every ground event's charge (a rough triangle's own charge, a table
event's blend of its grid curves' charges, as CurveTables::charge does), in
the format step4_report reads; ground events never use the accepted model.
"""

import json
import os
import sys

from .step4_events import check_tables, read_sinks, read_tsv

PREFIX = 'sky130_fd_sc_hd__'
RAIL_V = {'vdd': 1.8, 'vss': 0.0}
SOLVER_FLOOR_V = 1e-6  # cpu_droop leaves out per-node maxima at or below this


def load(path):
    with open(path) as handle:
        return json.load(handle)


def map_windows(solve):
    """The windows a solve's per-node maxima cover: a merged result names them in map_windows;
    a raw solve's maxima cover all of its own windows."""
    if 'map_windows' in solve:
        return sorted(solve['map_windows'])
    return sorted(window['name'] for window in solve['windows'])


def write_new(path, payload):
    with open(path, 'x') as handle:
        json.dump(payload, handle, indent=1)
        handle.write('\n')


def cell_nodes(extract):
    """[(instance, cell type, VPWR node, VGND node)] of cells attached to both grids."""
    cells = {row['inst']: row['cell'][len(PREFIX):] if row['cell'].startswith(PREFIX) else row['cell']
             for row in read_tsv(os.path.join(extract, 'insts.tsv'))}
    vdd = read_sinks(os.path.join(extract, 'vdd-grid.sp'), 'VPWR')
    vss = read_sinks(os.path.join(extract, 'vss-grid.sp'), 'VGND')
    return [(instance, cells.get(instance, 'other'), vdd[instance], vss[instance])
            for instance in sorted(vdd) if instance in vss]


def bound(argv):
    extract, vdd_dir, vss_dir, out = argv[:4]
    count = int(argv[argv.index('--cells') + 1]) if '--cells' in argv else 200
    vdd, vss = load(os.path.join(vdd_dir, 'solve.json')), load(os.path.join(vss_dir, 'solve.json'))
    windows = map_windows(vdd)
    if windows != map_windows(vss):
        raise SystemExit('the two solves do not cover the same map windows')
    dip, bounce = vdd['node_max_droop_v'], vss['node_max_droop_v']
    rows = []
    for instance, cell, vdd_node, vss_node in cell_nodes(extract):
        # A node the solver left out stayed at or below its floor; count it there, so a cell with
        # one quiet rail still ranks by the other.
        d, b = dip.get(vdd_node, SOLVER_FLOOR_V), bounce.get(vss_node, SOLVER_FLOOR_V)
        rows.append({'instance': instance, 'cell': cell, 'vdd_node': vdd_node, 'vss_node': vss_node,
                     'dip_mv': d * 1e3, 'bounce_mv': b * 1e3, 'bound_mv': (d + b) * 1e3})
    rows.sort(key=lambda row: (-row['bound_mv'], row['instance']))
    os.mkdir(out)
    worst = {name: max(solve['windows'], key=lambda w: w['worst_droop_v']) for name, solve in (('vdd', vdd), ('vss', vss))}
    write_new(os.path.join(out, 'bound.json'), {
        'format': 'droop-cpu-droop-squeeze-bound-v1', 'map_windows': windows,
        # The traced cells hold the chip's worst squeeze if their largest squeeze reaches this bound.
        'largest_untraced_bound_mv': rows[count]['bound_mv'] if len(rows) > count else None,
        'worst_dip': {'edge': worst['vdd']['name'], 'mv': worst['vdd']['worst_droop_v'] * 1e3,
                      'node': worst['vdd']['worst_node'], 'time_ps': worst['vdd']['worst_time_ps']},
        'worst_bounce': {'edge': worst['vss']['name'], 'mv': worst['vss']['worst_droop_v'] * 1e3,
                         'node': worst['vss']['worst_node'], 'time_ps': worst['vss']['worst_time_ps']},
        'cells': len(rows), 'traced': count, 'top': rows[:count]})
    write_new(os.path.join(out, 'vdd-nodes.json'), sorted({row['vdd_node'] for row in rows[:count]}))
    write_new(os.path.join(out, 'vss-nodes.json'), sorted({row['vss_node'] for row in rows[:count]}))
    print(json.dumps({'cells': len(rows), 'largest_bound': rows[0] if rows else None}, indent=1))


def squeeze(argv):
    out, vdd_dir, vss_dir = argv[:3]
    bound_record = load(os.path.join(out, 'bound.json'))
    top = bound_record['top']
    vdd, vss = load(os.path.join(vdd_dir, 'solve.json')), load(os.path.join(vss_dir, 'solve.json'))
    vss_windows = {w['name']: w for w in vss['windows']}
    if sorted(vss_windows) != sorted(w['name'] for w in vdd['windows']):
        raise SystemExit('the two solves cover different windows')
    if sorted(vss_windows) != sorted(bound_record['map_windows'] or []):
        raise SystemExit('the traced solves do not cover the bound\'s map windows')
    results = {row['instance']: dict(row, windows={}) for row in top}
    for window in vdd['windows']:
        other = vss_windows[window['name']]
        for row in top:
            dips = [RAIL_V['vdd'] - v for v in window['traces_v'][row['vdd_node']]]
            bounces = [RAIL_V['vss'] - v for v in other['traces_v'][row['vss_node']]]
            if len(dips) != len(bounces):
                raise SystemExit(f'{window["name"]}: the traces have different lengths')
            step, value = max(enumerate(d + b for d, b in zip(dips, bounces)), key=lambda item: item[1])
            results[row['instance']]['windows'][window['name']] = {
                'squeeze_mv': value * 1e3, 'time_ps': step * vdd['step_ps'],
                'dip_mv_then': dips[step] * 1e3, 'bounce_mv_then': bounces[step] * 1e3,
                'dip_max_mv': max(dips) * 1e3, 'bounce_max_mv': max(bounces) * 1e3}
    cells = []
    for row in results.values():
        best_name = max(row['windows'], key=lambda name: row['windows'][name]['squeeze_mv'])
        best = row['windows'][best_name]
        cells.append({'instance': row['instance'], 'cell': row['cell'], 'squeeze_mv': best['squeeze_mv'],
                      'edge': best_name, 'time_ps': best['time_ps'], 'dip_mv_then': best['dip_mv_then'],
                      'bounce_mv_then': best['bounce_mv_then'], 'bound_mv': row['bound_mv'],
                      'windows': row['windows']})
    cells.sort(key=lambda c: (-c['squeeze_mv'], c['instance']))
    untraced = bound_record.get('largest_untraced_bound_mv')
    write_new(os.path.join(out, 'squeeze.json'), {
        'format': 'droop-cpu-droop-squeeze-v1', 'windows': [w['name'] for w in vdd['windows']],
        'largest_untraced_bound_mv': untraced,
        'worst_is_the_chips': bool(cells) and (untraced is None or cells[0]['squeeze_mv'] >= untraced),
        'worst': {k: cells[0][k] for k in ('instance', 'cell', 'squeeze_mv', 'edge', 'time_ps', 'dip_mv_then',
                                           'bounce_mv_then', 'bound_mv')} if cells else None,
        'cells': cells})
    print(json.dumps({k: cells[0][k] for k in ('instance', 'cell', 'squeeze_mv', 'edge', 'bound_mv')}, indent=1))


def charges(argv):
    events_path, tables_dir, out = argv[:3]
    from cell_char import table
    events = load(events_path)
    if events.get('rail') != 'vss':
        raise SystemExit(f'{events_path} is not a ground events file')
    check_tables(events, tables_dir)
    tables = table.read(tables_dir)
    step = tables['step_s']
    totals = [[[float(c.sum() * step) for c in row] for row in entry['curves']] for entry in tables['classes']]
    windows = []
    for window in events['windows']:
        values = []
        for event in window['events']:
            if event[2] == 't':
                values.append(event[3])
            elif event[2] == 'c':
                entry = tables['classes'][event[3]]
                s, l = table.locate(entry['slews_s'], event[4]), table.locate(entry['loads_f'], event[5])
                if s is None or l is None:
                    raise SystemExit(f'table event outside its grid: {event}')
                (i0, i1, u), (j0, j1, w) = s, l
                q = totals[event[3]]
                values.append((1 - u) * (1 - w) * q[i0][j0] + u * (1 - w) * q[i1][j0]
                              + (1 - u) * w * q[i0][j1] + u * w * q[i1][j1])
            else:
                raise SystemExit(f'a ground event uses the accepted model: {event}')
        windows.append({'name': window['name'], 'charges_c': values})
    with open(out, 'x') as handle:
        json.dump({'format': 'droop-cpu-droop-charges-v1', 'windows': windows}, handle)
    print(f'{sum(len(w["charges_c"]) for w in windows)} events, {sum(sum(w["charges_c"]) for w in windows) * 1e12:.1f} pC')


def main(argv):
    commands = {'bound': bound, 'squeeze': squeeze, 'charges': charges}
    if len(argv) < 2 or argv[1] not in commands:
        print(__doc__)
        sys.exit(2)
    commands[argv[1]](argv[2:])


if __name__ == '__main__':
    main(sys.argv)
