"""Step 4 (second half): solve the event windows in parallel and merge the results.

Usage: python3 -B -m cpu_droop.step4_solve CPU_DROOP_BINARY GRID EVENTS_JSON MODEL_DIR OUT_DIR SHARDS
           [--capacitance-scale X] [--windows NAME,NAME,...] [--tables TABLES_DIR]

Splits the windows round-robin into SHARDS event files (node capacitance
multiplied by X), runs one cpu_droop process per shard, and merges their
outputs into OUT_DIR/solve.json. OUT_DIR must not exist. --tables passes step 5's
curve tables to cpu_droop.
"""

import json
import os
import subprocess
import sys

from .step4_events import check_tables


def main(argv):
    binary, grid, events_path, model, out, shards = argv[1:7]
    shards = int(shards)
    options = dict(zip(argv[7::2], argv[8::2]))
    scale = float(options.get('--capacitance-scale', '1'))
    chosen = set(options['--windows'].split(',')) if '--windows' in options else None
    os.mkdir(out)
    with open(events_path) as handle:
        events = json.load(handle)
    check_tables(events, options.get('--tables'))
    windows = [w for w in events['windows'] if chosen is None or w['name'] in chosen]
    capacitance = {node: farads * scale for node, farads in events['node_capacitance_f'].items()}
    processes = []
    for shard in range(shards):
        part = dict(events, node_capacitance_f=capacitance, windows=windows[shard::shards])
        if not part['windows']:
            continue
        path = os.path.join(out, f'events-{shard}.json')
        with open(path, 'x') as handle:
            json.dump(part, handle)
        log = open(os.path.join(out, f'solve-{shard}.log'), 'x')
        processes.append((shard, log, subprocess.Popen(
            [binary, grid, path, model, os.path.join(out, f'solve-{shard}.json')]
            + ([options['--tables']] if '--tables' in options else []), stdout=log, stderr=log)))
    for shard, log, process in processes:
        if process.wait() != 0:
            raise SystemExit(f'shard {shard} failed; see solve-{shard}.log')
        log.close()
    merged, node_droop, seconds = [], {}, 0.0
    for shard, _, _ in processes:
        with open(os.path.join(out, f'solve-{shard}.json')) as handle:
            part = json.load(handle)
        merged += part['windows']
        seconds = max(seconds, part['seconds'])
        for node, droop in part['node_max_droop_v'].items():
            node_droop[node] = max(node_droop.get(node, 0.0), droop)
        os.remove(os.path.join(out, f'events-{shard}.json'))
    edges = {w['name']: w['edge_ps'] for w in windows}
    for window in merged:
        window['edge_ps'] = edges[window['name']]
    merged.sort(key=lambda w: w['edge_ps'])
    result = {'format': 'droop-cpu-droop-merged-v1', 'capacitance_scale': scale, 'shards': len(processes),
              'wall_seconds': seconds, 'step_ps': events['step_ps'], 'window_ps': events['window_ps'],
              'windows': merged, 'node_max_droop_v': node_droop}
    with open(os.path.join(out, 'solve.json'), 'x') as handle:
        json.dump(result, handle)
    worst = max(merged, key=lambda w: w['worst_droop_v'])
    print(json.dumps({'windows': len(merged), 'worst_window': worst['name'],
                      'worst_droop_mv': round(worst['worst_droop_v'] * 1e3, 4),
                      'worst_node': worst['worst_node'], 'wall_seconds': round(seconds)}))


if __name__ == '__main__':
    main(sys.argv)
