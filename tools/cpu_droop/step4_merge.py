"""Step 4 (merge): combine solved batches into one result.

Usage: python3 -B -m cpu_droop.step4_merge OUT_DIR MAP_DIR BASE_DIR [BASE_DIR ...] [--replace DIR]

Windows come from the BASE_DIRs; a window also solved in the --replace folder
takes that result instead. The per-node map (largest droop per grid node) comes
from MAP_DIR, because a batch's per-node maxima cannot be split back into its
windows. Writes OUT_DIR/solve.json; OUT_DIR must not exist.
"""

import json
import os
import sys


def load(folder):
    with open(os.path.join(folder, 'solve.json')) as handle:
        return json.load(handle)


def main(argv):
    out, map_dir = argv[1:3]
    rest = argv[3:]
    replace = None
    if '--replace' in rest:
        position = rest.index('--replace')
        replace, rest = rest[position + 1], rest[:position] + rest[position + 2:]
    windows = {}
    sources = {}
    for folder in rest:
        for window in load(folder)['windows']:
            if window['name'] in windows:
                raise SystemExit(f'{window["name"]} is in more than one batch')
            windows[window['name']] = window
            sources[window['name']] = os.path.basename(folder)
    replaced = 0
    if replace:
        for window in load(replace)['windows']:
            if window['name'] not in windows:
                raise SystemExit(f'{window["name"]} replaces nothing')
            windows[window['name']] = window
            sources[window['name']] = os.path.basename(replace)
            replaced += 1
    reference = load(rest[0])
    merged = sorted(windows.values(), key=lambda w: w['edge_ps'])
    map_solve = load(map_dir)
    os.mkdir(out)
    result = {'format': 'droop-cpu-droop-merged-v1', 'step_ps': reference['step_ps'],
              'window_ps': reference['window_ps'], 'windows': merged,
              'node_max_droop_v': map_solve['node_max_droop_v'],
              'map_windows': [w['name'] for w in map_solve['windows']],
              'sources': sources, 'replaced': replaced}
    with open(os.path.join(out, 'solve.json'), 'x') as handle:
        json.dump(result, handle)
    print(json.dumps({'windows': len(merged), 'replaced': replaced, 'map_windows': len(result['map_windows'])}))


if __name__ == '__main__':
    main(sys.argv)
