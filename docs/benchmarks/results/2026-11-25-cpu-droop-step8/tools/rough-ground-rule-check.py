"""Rough ground rule check (diagnostic): at every grid point of every tabled ground class,
compare the rough ground charge under the old rule (copy of the VDD triangle) and the
charge-conservation rule (VDD triangle minus C*V for a rising output, plus C*V for a falling
one) with the transistor-level table's ground charge."""
import json, sys, statistics
import numpy as np
sys.dont_write_bytecode = True
tools, liberty_path, tables_vss, tables_vdd = sys.argv[1:5]
sys.path.insert(0, tools)
from cpu_droop import liberty, pulses
_, lib = liberty.load(liberty_path)

def load_tables(folder):
    meta = json.load(open(folder + '/tables.json'))
    values = np.fromfile(folder + '/tables.bin', dtype='<f8')
    bins, step = meta['bins'], meta['step_s']
    out = {}
    for c in meta['classes']:
        slews, loads = c['slews_s'], c['loads_f']
        base = c['offset_values'] // bins
        q = {}
        for i, s in enumerate(slews):
            for j, l in enumerate(loads):
                k = base + i * len(loads) + j
                q[(i, j)] = float(values[k * bins:(k + 1) * bins].sum() * step)
        out[(c['class_key'], c.get('variant'))] = (slews, loads, q, c)
    return out

vss, vdd = load_tables(tables_vss), load_tables(tables_vdd)
rows = []
for (key, variant), (slews, loads, q, c) in vss.items():
    cell_name, pin_name, edge, state, st = c['cell'], c['pin'], c['edge'], dict(c['before']), c['stored']
    before, stored, pin = sorted(state.items()), st, pin_name
    cell = lib[cell_name]
    old_err, new_err, cons = [], [], []
    for (i, j), q_tab in q.items():
        slew_ns, load_pf = slews[i] * 1e9, loads[j] * 1e12
        parts, changes = pulses.event_parts(cell, pin_name, edge, state, st, max(slew_ns, 1e-3), load_pf, 'half')
        old = sum(c for c, _ in parts)
        new = old
        for output, direction in changes.items():
            new += (-1 if direction == 'rise' else 1) * load_pf * 1e-12 * pulses.VDD
        old_err.append(old / q_tab if q_tab else float('nan'))
        new_err.append(new / q_tab if q_tab else float('nan'))
        if (key, None) in vdd:
            q_vdd = vdd[(key, None)][2].get((i, j))
            if q_vdd is not None:
                expect = sum((1 if d == 'rise' else -1) * load_pf * 1e-12 * pulses.VDD for d in changes.values())
                cons.append((q_vdd - q_tab - expect) / max(abs(q_vdd), abs(q_tab)))
    rows.append({'class': f'{cell_name[16:]} {pin} {edge} ' + ','.join(f"{n}={int(v) if isinstance(v,bool) else v}" for n, v in before)
                 + ('' if stored is None else f' q={stored}') + ('' if variant is None else f' [{variant}]'),
                 'outputs': ','.join(f'{o}:{d}' for o, d in changes.items()) or 'none',
                 'old_median_ratio': statistics.median(old_err), 'new_median_ratio': statistics.median(new_err),
                 'old_worst': max(old_err, key=lambda r: abs(r - 1)), 'new_worst': max(new_err, key=lambda r: abs(r - 1)),
                 'conservation_worst': max(cons, key=abs) if cons else None})
for r in sorted(rows, key=lambda r: r['class']):
    print(f"{r['class'][:60]:60s} {r['outputs']:9s} old {r['old_median_ratio']:7.2f} ({r['old_worst']:7.2f})  new {r['new_median_ratio']:6.2f} ({r['new_worst']:6.2f})"
          + ('' if r['conservation_worst'] is None else f"  cons {r['conservation_worst']:+.3f}"))
def summary(name):
    v = [abs(np.log(r[name])) for r in rows if r[name] > 0]
    return statistics.median(v), len([r for r in rows if r[name] <= 0])
print('median |log ratio| old', summary('old_median_ratio'), 'new', summary('new_median_ratio'))
json.dump(rows, open(sys.argv[5], 'w'), indent=1)
