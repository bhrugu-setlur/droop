"""Step 4 (report): summarize the solved windows into tables and a droop map.

Usage: python3 -B -m cpu_droop.step4_report EXTRACT_DIR EVENTS_JSON CHARGES_JSON MAIN_SOLVE_DIR OUT_DIR
           [--sensitivity SCALE:SOLVE_DIR ...] [--rail vss]

Writes OUT_DIR/summary.json, OUT_DIR/edges.csv and OUT_DIR/droop-map.svg.
Grid node names carry their layout position in database units (1000 per um).
With --rail vss (step 7) the solve is of the ground grid: its "droop" is the
ground bounce, and cells are found by their VGND attachments.
"""

import collections
import csv
import json
import os
import re
import sys

from .step4_events import read_sinks, read_tsv

PREFIX = 'sky130_fd_sc_hd__'
KIND_NAMES = {'m': 'accepted model', 'c': 'step 5 table', 't': 'rough'}


def position(node):
    match = re.search(r'_(\d+)_(\d+)$', node)
    return (int(match.group(1)) / 1000.0, int(match.group(2)) / 1000.0) if match else None


def load(path):
    with open(path) as handle:
        return json.load(handle)


def svg_map(node_droop, worst, size_um, path, basis, bins=128, what='VDD droop'):
    """Largest droop in each square of a bins x bins grid over the die, coloured by droop;
    squares below 1% of the largest droop are left blank."""
    largest = max(node_droop.values())
    width = 640
    cell = width / bins
    grid = {}
    for node, droop in node_droop.items():
        where = position(node)
        if where:
            key = (min(bins - 1, int(where[0] / size_um * bins)), min(bins - 1, int(where[1] / size_um * bins)))
            grid[key] = max(grid.get(key, 0.0), droop)

    def colour(share):
        return f'rgb({int(255 * min(1, 2 * share))},{int(255 * min(1, 2 * (1 - share)))},60)'

    lines = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width + 170}" height="{width + 40}" '
             f'font-family="sans-serif" font-size="12">',
             f'<rect x="0" y="0" width="{width}" height="{width}" fill="#f4f4f4" stroke="#888"/>']
    for (i, j), droop in sorted(grid.items()):
        if droop >= 0.01 * largest:
            lines.append(f'<rect x="{i * cell:.2f}" y="{width - (j + 1) * cell:.2f}" width="{cell:.2f}" '
                         f'height="{cell:.2f}" fill="{colour(droop / largest)}"/>')
    wx, wy = position(worst)
    scale = width / size_um
    lines.append(f'<circle cx="{wx * scale:.1f}" cy="{width - wy * scale:.1f}" r="9" fill="none" '
                 f'stroke="black" stroke-width="2"/>')
    for k, share in enumerate((1.0, 0.5, 0.01)):
        lines.append(f'<rect x="{width + 14}" y="{22 + 22 * k}" width="12" height="12" fill="{colour(share)}"/>'
                     f'<text x="{width + 32}" y="{33 + 22 * k}">{largest * share * 1e3:.2f} mV</text>')
    lines.append(f'<text x="{width + 12}" y="110">ring: worst node</text>')
    lines.append(f'<text x="4" y="{width + 28}">Largest {what} per {size_um / bins:.1f} um square over {basis}; '
                 f'{size_um:.0f} x {size_um:.0f} um die.</text>')
    lines.append('</svg>')
    with open(path, 'x') as handle:
        handle.write('\n'.join(lines) + '\n')


def main(argv):
    extract, events_path, charges_path, main_dir, out = argv[1:6]
    pairs = list(zip(argv[6::2], argv[7::2]))
    if len(argv[6:]) % 2 or any(name not in ('--sensitivity', '--rail') for name, _ in pairs):
        raise SystemExit(f'unknown or incomplete options {argv[6:]}')
    sensitivity = [value.split(':', 1) for name, value in pairs if name == '--sensitivity']
    rail = next((value for name, value in pairs if name == '--rail'), 'vdd')
    if rail not in ('vdd', 'vss'):
        raise SystemExit('--rail must be vdd or vss')
    grid_file, pin = ('vdd-grid.sp', 'VPWR') if rail == 'vdd' else ('vss-grid.sp', 'VGND')
    os.mkdir(out)
    solve = load(os.path.join(main_dir, 'solve.json'))
    events = load(events_path)
    if events.get('rail', 'vdd') != rail:
        raise SystemExit(f'{events_path} is a {events.get("rail", "vdd")} events file, not {rail}')
    charges = {w['name']: w['charges_c'] for w in load(charges_path)['windows']}
    cells = {row['inst']: row['cell'][len(PREFIX):] for row in read_tsv(os.path.join(extract, 'insts.tsv'))}
    node_cell = {}
    for instance, node in read_sinks(os.path.join(extract, grid_file), pin).items():
        node_cell.setdefault(node, cells.get(instance, 'other'))
    by_type = collections.defaultdict(lambda: [0, 0.0])
    charge_by_kind = {'m': 0.0, 'c': 0.0, 't': 0.0}
    for window in events['windows']:
        for event, charge in zip(window['events'], charges[window['name']]):
            cell_type = event[6] if len(event) > 6 else node_cell.get(event[0], 'other')
            entry = by_type[(cell_type, event[2])]
            entry[0] += 1
            entry[1] += charge
            charge_by_kind[event[2]] += charge
    model_charge, table_charge, rough_charge = charge_by_kind['m'], charge_by_kind['c'], charge_by_kind['t']
    windows = solve['windows']
    rows = []
    for window in windows:
        x, y = position(window['worst_node'])
        rows.append({'edge': window['name'], 'edge_ns': window['edge_ps'] / 1000,
                     'worst_droop_mv': window['worst_droop_v'] * 1e3, 'worst_time_ps': window['worst_time_ps'],
                     'worst_x_um': x, 'worst_y_um': y, 'charge_pc': window['charge_c'] * 1e12,
                     'model_events': window['model_events'], 'table_events': window.get('table_events', 0),
                     'rough_events': window['rough_events'],
                     'settle_uv': window['final_spread_v'] * 1e6})
    with open(os.path.join(out, 'edges.csv'), 'x', newline='') as handle:
        writer = csv.DictWriter(handle, fieldnames=list(rows[0]), lineterminator='\n')
        writer.writeheader()
        for row in rows:
            writer.writerow({k: (round(v, 6) if isinstance(v, float) else v) for k, v in row.items()})
    worst = max(windows, key=lambda w: w['worst_droop_v'])
    ranked = sorted(windows, key=lambda w: -w['worst_droop_v'])

    def stats(kind):
        values = sorted(w['worst_droop_v'] * 1e3 for w in windows if w['name'].endswith(kind))
        return {'edges': len(values), 'median_mv': values[len(values) // 2], 'max_mv': values[-1]}

    sensitivities = {}
    for scale, folder in sensitivity:
        other = {w['name']: w['worst_droop_v'] for w in load(os.path.join(folder, 'solve.json'))['windows']}
        ratios = [other[name] / next(w['worst_droop_v'] for w in windows if w['name'] == name) for name in other]
        sensitivities[scale] = {'windows': len(other), 'worst_mv': max(other.values()) * 1e3,
                                'ratio_min': min(ratios), 'ratio_max': max(ratios)}
    total = model_charge + table_charge + rough_charge
    top_types = sorted(by_type.items(), key=lambda item: -abs(item[1][1]))[:15]
    size_um = max(max(p) for p in (position(n) for n in solve['node_max_droop_v']) if p)
    summary = {
        'format': 'droop-cpu-droop-report-v1', 'rail': rail,
        'windows': len(windows), 'step_ps': solve['step_ps'], 'window_ps': solve['window_ps'],
        'worst': {'edge': worst['name'], 'droop_mv': worst['worst_droop_v'] * 1e3,
                  'time_after_edge_ps': worst['worst_time_ps'], 'node': worst['worst_node'],
                  'position_um': position(worst['worst_node'])},
        'rising_edges': stats('rise'), 'falling_edges': stats('fall'),
        'top_edges': [{'edge': w['name'], 'droop_mv': w['worst_droop_v'] * 1e3} for w in ranked[:10]],
        'largest_settle_uv': max(w['final_spread_v'] for w in windows) * 1e6,
        'charge': {'total_pc': total * 1e12, 'accepted_model_share': model_charge / total,
                   'step5_table_share': table_charge / total, 'rough_share': rough_charge / total,
                   'average_current_ma': total / (len(windows) * 50e-9) * 1e3},
        'top_cell_types_by_charge': [{'cell': cell, 'kind': KIND_NAMES[kind],
                                      'events': count, 'charge_pc': charge * 1e12}
                                     for (cell, kind), (count, charge) in top_types],
        'capacitance_sensitivity': sensitivities,
        'die_um': size_um,
    }
    with open(os.path.join(out, 'summary.json'), 'x') as handle:
        json.dump(summary, handle, indent=1)
        handle.write('\n')
    if 'map_windows' in solve:
        rising = sum(name.endswith('rise') for name in solve['map_windows'])
        basis = f"{rising} busiest rising and {len(solve['map_windows']) - rising} falling clock edges"
    else:
        basis = 'all clock edges'
    summary['map_basis'] = basis
    with open(os.path.join(out, 'summary.json'), 'w') as handle:
        json.dump(summary, handle, indent=1)
        handle.write('\n')
    svg_map(solve['node_max_droop_v'], worst['worst_node'], size_um, os.path.join(out, 'droop-map.svg'), basis,
            what='VDD droop' if rail == 'vdd' else 'VSS bounce')
    print(json.dumps({k: summary[k] for k in ('worst', 'rising_edges', 'falling_edges', 'charge',
                                              'capacitance_sensitivity', 'largest_settle_uv')}, indent=1))


if __name__ == '__main__':
    main(sys.argv)
