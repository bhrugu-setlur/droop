"""Estimate 6 against estimate 5: worst values, the worst spot, charges, the rough ground pulses, and
whether the 200 traced cells match a squeeze bound recomputed with the branch's code (1 uV floor).

Usage: python3 -B compare.py TOOLS_DIR EXTRACT_DIR ESTIMATE_5 ESTIMATE_6 BOUND_RECHECK_DIR OUT_JSON
"""
import json, os, sys
tools, extract, e5, e6, recheck, out = sys.argv[1:7]
sys.path.insert(0, tools)
from cpu_droop import step7_squeeze
from cpu_droop.step4_events import read_sinks


def load(path):
    with open(path) as handle:
        return json.load(handle)


def squeeze_dir(folder):
    # Estimate 5's squeeze was redone into squeeze-2 (its run record says why); estimate 6's is squeeze/.
    redo = os.path.join(folder, 'squeeze-2')
    return redo if os.path.exists(os.path.join(redo, 'squeeze.json')) else os.path.join(folder, 'squeeze')


def summary(folder):
    result = {}
    for rail in ('vdd', 'vss'):
        report = load(os.path.join(folder, f'{rail}-report', 'summary.json'))
        result[rail] = {key: report[key] for key in ('worst', 'rising_edges', 'falling_edges', 'charge',
                                                     'capacitance_sensitivity')}
    squeeze = load(os.path.join(squeeze_dir(folder), 'squeeze.json'))
    result['squeeze'] = {'worst': squeeze['worst'], 'largest_untraced_bound_mv': squeeze['largest_untraced_bound_mv'],
                         'worst_is_the_chips': squeeze['worst_is_the_chips'],
                         'top10': [{k: c[k] for k in ('instance', 'cell', 'squeeze_mv', 'edge')}
                                   for c in sorted(squeeze['cells'], key=lambda c: -c['squeeze_mv'])[:10]]}
    return result


def all_edge_caps(folder):
    """Every cell's worst dip plus worst bounce over all edges (batch maxima; absent nodes at 1 uV)."""
    maxima = {}
    for rail in ('vdd', 'vss'):
        best = {}
        for name in sorted(os.listdir(folder)):
            if name.startswith(f'{rail}-batch-') and os.path.isdir(os.path.join(folder, name)):
                for node, value in load(os.path.join(folder, name, 'solve.json'))['node_max_droop_v'].items():
                    best[node] = max(best.get(node, 0.0), value)
        maxima[rail] = best
    caps = {}
    for instance, cell, vdd_node, vss_node in step7_squeeze.cell_nodes(extract):
        caps[instance] = (maxima['vdd'].get(vdd_node, 1e-6) + maxima['vss'].get(vss_node, 1e-6)) * 1e3
    return caps


five, six = summary(e5), summary(e6)
caps = all_edge_caps(e6)
traced = {c['instance'] for c in load(os.path.join(e6, 'squeeze', 'squeeze.json'))['cells']}
worst = six['squeeze']['worst']
others = sorted(((v, k) for k, v in caps.items() if k != worst['instance']), reverse=True)
old_top = [row['instance'] for row in load(os.path.join(e6, 'squeeze', 'bound.json'))['top']]
new_bound = load(os.path.join(recheck, 'bound.json'))
new_top = [row['instance'] for row in new_bound['top']]
place = {}
for name, folder in (('estimate_5', e5), ('estimate_6', e6)):
    cells = {c['instance']: c for c in load(os.path.join(squeeze_dir(folder), 'squeeze.json'))['cells']}
    row = cells.get('place2595')
    place[name] = None if row is None else {k: row[k] for k in ('squeeze_mv', 'edge', 'time_ps', 'dip_mv_then',
                                                                 'bounce_mv_then', 'bound_mv')}
events = load(os.path.join(e6, 'events-vss.json'))
rough = [e for w in events['windows'] for e in w['events'] if e[2] == 't']
result = {
    'estimate_5': five, 'estimate_6': six, 'place2595': place,
    'all_edges': {'worst_cell_cap_mv': caps[worst['instance']],
                  'largest_other_cap': {'instance': others[0][1], 'mv': others[0][0]},
                  'cells_whose_cap_reaches_the_traced_worst': [k for v, k in others if v >= worst['squeeze_mv']]},
    'traced_set': {'same_200_as_recomputed_bound': set(old_top) == set(new_top),
                   'only_in_run': sorted(set(old_top) - set(new_top)),
                   'only_in_recomputed': sorted(set(new_top) - set(old_top)),
                   'recomputed_largest_untraced_bound_mv': new_bound['largest_untraced_bound_mv'],
                   'traced_cells': len(traced)},
    'rough_ground': {'triangles': len(rough), 'negative': sum(1 for e in rough if e[3] < 0),
                     'charge_pc': sum(e[3] for e in rough) * 1e12,
                     'negative_charge_pc': sum(e[3] for e in rough if e[3] < 0) * 1e12},
}
with open(out, 'x') as handle:
    json.dump(result, handle, indent=1)
print(json.dumps({'vdd': six['vdd']['worst'], 'vss': six['vss']['worst'], 'squeeze': worst,
                  'all_edges': result['all_edges'], 'traced_set': result['traced_set'],
                  'place2595': place}, indent=1))
