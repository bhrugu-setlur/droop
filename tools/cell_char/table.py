"""Event-class grids, linear interpolation of stored curves, and the table files.

A class's grid spans the CPU's own slew and load range for it, widened by
WIDEN on each side (by ratio). An axis with a range wider than RATIO_SPACING
times is spaced by ratio, otherwise evenly; an axis whose range is a single
value (a load of zero) has one point. Curves are per-step mean currents on one
shared step grid, and a query point gets the point-by-point linear (bilinear)
blend of its neighbouring grid curves.

Files: tables.json lists the classes, their axes and where their curves sit in
tables.bin (little-endian float64, curves in class order, slew-major); its
`bin_sha256` fingerprints tables.bin. `rail` says which current the curves are:
'vdd' (drawn from the supply) or 'vss' (sent into ground); sets written before
step 7 have no `rail` and are VDD. A class may carry a `variant` that keeps it
apart from another class with the same class key (step 7's ground curves for
accepted-model events).
"""

import hashlib
import json
import os

import numpy as np

POINTS = 5
WIDEN = 1.1
RATIO_SPACING = 4.0
FORMAT = 'droop-cell-char-tables-v1'


def axis(low, high, points=POINTS):
    if low < 0 or high < low:
        raise ValueError(f'bad range {low}..{high}')
    if high == low:
        return [float(low)]
    low, high = (low / WIDEN if low > 0 else 0.0), high * WIDEN
    if low > 0 and high / low > RATIO_SPACING:
        return [float(x) for x in np.geomspace(low, high, points)]
    return [float(x) for x in np.linspace(low, high, points)]


def locate(values, x):
    """(lower index, upper index, weight of the upper) for x inside the axis, else None."""
    if len(values) == 1:
        return (0, 0, 0.0) if x == values[0] else None
    if not values[0] <= x <= values[-1]:
        return None
    upper = min(max(int(np.searchsorted(values, x, side='right')), 1), len(values) - 1)
    lower = upper - 1
    return lower, upper, (x - values[lower]) / (values[upper] - values[lower])


def blend(curves, slews, loads, slew, load):
    """Bilinear blend of grid curves (curves[i][j] at slews[i], loads[j]); None outside."""
    s, l = locate(slews, slew), locate(loads, load)
    if s is None or l is None:
        return None
    (i0, i1, u), (j0, j1, w) = s, l
    return ((1 - u) * (1 - w) * curves[i0][j0] + u * (1 - w) * curves[i1][j0]
            + (1 - u) * w * curves[i0][j1] + u * w * curves[i1][j1])


def left_out(slews, loads):
    """Grid points to predict from the points two steps around them, with those points.

    Returns [((i, j), (slew indexes, load indexes)), ...] for every point inside
    on at least one axis; an axis on which the point is at the edge keeps its
    own index.
    """
    out = []
    for i in range(len(slews)):
        for j in range(len(loads)):
            inner_i, inner_j = 0 < i < len(slews) - 1, 0 < j < len(loads) - 1
            if inner_i or inner_j:
                out.append(((i, j), ((i - 1, i + 1) if inner_i else (i, i), (j - 1, j + 1) if inner_j else (j, j))))
    return out


def predict_left_out(curves, slews, loads, i, j, around):
    (a, b), (c, d) = around
    sub_slews = [slews[a], slews[b]] if a != b else [slews[i]]
    sub_loads = [loads[c], loads[d]] if c != d else [loads[j]]
    sub = [[curves[x][y] for y in ((c, d) if c != d else (j,))] for x in ((a, b) if a != b else (i,))]
    return blend(sub, sub_slews, sub_loads, slews[i], loads[j])


def write(folder, classes, start_s, step_s, bins, rail='vdd', extra=None):
    """`classes`: [{'key': {...}, 'slews_s': [...], 'loads_f': [...], 'curves': [[array, ...], ...]}]."""
    os.mkdir(folder)
    index, offset = [], 0
    with open(os.path.join(folder, 'tables.bin'), 'xb') as handle:
        for number, entry in enumerate(classes):
            for row in entry['curves']:
                for curve in row:
                    curve = np.asarray(curve, dtype='<f8')
                    if curve.shape != (bins,) or not np.all(np.isfinite(curve)):
                        raise ValueError(f'class {number}: curve shape {curve.shape} or values are wrong')
                    handle.write(curve.tobytes())
            index.append({'id': number, **entry['key'], 'slews_s': entry['slews_s'], 'loads_f': entry['loads_f'],
                          'offset_values': offset})
            offset += len(entry['slews_s']) * len(entry['loads_f']) * bins
    with open(os.path.join(folder, 'tables.bin'), 'rb') as handle:
        digest = hashlib.sha256(handle.read()).hexdigest()
    payload = {'format': FORMAT, 'start_s': start_s, 'step_s': step_s, 'bins': bins, 'rail': rail,
               'bin_sha256': digest, **(extra or {}), 'classes': index}
    with open(os.path.join(folder, 'tables.json'), 'x') as handle:
        json.dump(payload, handle, indent=1)
        handle.write('\n')
    return payload


def read(folder):
    with open(os.path.join(folder, 'tables.json')) as handle:
        payload = json.load(handle)
    if payload['format'] != FORMAT:
        raise ValueError('not a cell_char tables file')
    with open(os.path.join(folder, 'tables.bin'), 'rb') as handle:
        data = handle.read()
    if hashlib.sha256(data).hexdigest() != payload['bin_sha256']:
        raise ValueError('tables.bin does not match tables.json')
    values = np.frombuffer(data, dtype='<f8')
    bins = payload['bins']
    for entry in payload['classes']:
        n, m = len(entry['slews_s']), len(entry['loads_f'])
        start = entry['offset_values']
        block = values[start:start + n * m * bins].reshape(n, m, bins)
        entry['curves'] = [[block[i, j] for j in range(m)] for i in range(n)]
    return payload


def class_key(event):
    """A stable text key for an event class (cell, pin, edge, other inputs, stored bit)."""
    return json.dumps([event['cell'], event['pin'], event['edge'], sorted(event['before'].items()),
                       event['stored']])
