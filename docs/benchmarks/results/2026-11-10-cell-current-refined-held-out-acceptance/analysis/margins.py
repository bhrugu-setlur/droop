"""Model-comparison and reference-precision margins of the refined held-out run.

Reads only the run's summary and case reports. Usage: python3 -I -B margins.py ATTEMPT_DIR
Each margin is error / allowance (1.0 is the limit)."""
import collections, hashlib, json, sys
A = sys.argv[1]
s = json.load(open(f'{A}/summary.json'))
model = collections.defaultdict(list)
precision = collections.defaultdict(list)
static = []
per_case = []
metrics = ['averaged_current_a', 'excess_energy_j', 'final_endpoint_a', 'initial_endpoint_a', 'integrated_shape_c', 'total_energy_j']
for entry in s['cases']:
    raw = open(f"{A}/{entry['report']}", 'rb').read()
    assert hashlib.sha256(raw).hexdigest() == entry['report_sha256']
    c = json.loads(raw)
    cid = c['case_id']
    key = (cid['event'], cid['slew_index'], cid['load_index'])
    comp = c['comparison']
    assert comp['outcome'] == 'pass' and c['outcome'] == 'pass' and c['precision']['all_checks_pass']
    worst = 0.0
    for m in metrics:
        r = comp[m]['error'] / comp[m]['allowance']
        assert comp[m]['passed'] == (comp[m]['error'] <= comp[m]['allowance'])
        model[m].append((r, key)); worst = max(worst, r)
    if comp['timing']['state'] == 'available':
        for t in ('t10_s', 't50_s', 't90_s'):
            r = comp['timing'][t]['error'] / comp['timing'][t]['allowance']
            model['timing_' + t].append((r, key)); worst = max(worst, r)
    else:
        model['timing_state_' + comp['timing']['state']].append((0.0, key))
    per_case.append((worst, key))
    for pair in c['precision']['event_pairs']:
        for m, v in pair.items():
            if m == 'timing_s':
                for t in v:
                    precision['timing_s_share_of_scaled_ceiling'].append((t['error'] / t['allowance'], key))
                    precision['timing_s_share_of_flat_2ps'].append((t['error'] / 2e-12, key))
                    assert t['passed'] == (t['error'] <= t['allowance'])
            elif isinstance(v, dict) and 'allowance' in v and v['allowance']:
                precision[m].append((v['error'] / v['allowance'], key))
                assert v['passed'] == (v['error'] <= v['allowance'])
    for v in c['precision']['static_control_activity_c']:
        static.append((v['error'] / v['allowance'], key))
def top(rows, n=1):
    rows = sorted(rows, reverse=True)
    return [[round(r, 4), list(k)] for r, k in rows[:n]]
per_case.sort(reverse=True)
bands = collections.Counter('over 0.9' if r > 0.9 else '0.75-0.9' if r > 0.75 else '0.5-0.75' if r > 0.5 else 'under 0.5' for r, _ in per_case)
out = {
 'cases': len(per_case),
 'model_worst_share_by_metric': {m: top(v) + [len(v)] for m, v in sorted(model.items())},
 'model_worst_cases': top(per_case, 10),
 'model_worst_share_bands': dict(bands),
 'model_median_worst_share': round(sorted(r for r, _ in per_case)[len(per_case) // 2], 4),
 'reference_precision_worst_share_by_metric': {m: top(v) for m, v in sorted(precision.items())},
 'static_control_activity_reported_over_ceiling': sum(r > 1 for r, _ in static),
 'static_control_activity_worst': top(static),
}
print(json.dumps(out, indent=1))
