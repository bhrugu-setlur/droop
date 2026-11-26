"""Step 1: measure the rough library pulses against the accepted five-cell model.

Usage: python3 -B -m cpu_droop.step1_compare LIBERTY MANIFEST PREDICTIONS_DIR OUT_JSON

For each of the 336 saved predictions of model 34d48aab, build the rough pulse
for the same event, slew and load under both energy readings, and compare charge,
peak current and peak time. Writes OUT_JSON (must not exist).
"""

import json
import os
import statistics
import sys

from . import liberty, pulses

CELL_PREFIX = 'sky130_fd_sc_hd__'


def model_summary(points):
    charge = sum((t1 - t0) * (i0 + i1) / 2 for (t0, i0), (t1, i1) in zip(points, points[1:]))
    peak_time, peak = max(points, key=lambda point: abs(point[1]))
    return charge, peak, peak_time


def event_inputs(event, cell):
    names = {name.lower(): name for name in cell.inputs}
    state = {name: False for name in cell.inputs}
    for entry in event['before']:
        state[names[entry['pin']]] = entry['bit'] == 'high'
    stored = None if event['q_before'] is None else event['q_before'] == 'high'
    return names[event['changed']], event['edge'], state, stored


def quantiles(values):
    values = sorted(values)
    pick = lambda q: values[min(len(values) - 1, int(q * (len(values) - 1) + 0.5))]
    return {'median': pick(0.5), 'p90': pick(0.9), 'max': values[-1], 'count': len(values)}


def main(argv):
    library_path, manifest_path, directory, out = argv[1:5]
    _, cells = liberty.load(library_path)
    with open(manifest_path) as handle:
        events = {event['id']: event for event in json.load(handle)['events']}
    with open(os.path.join(directory, 'index.json')) as handle:
        index = json.load(handle)
    rows = []
    for entry in index['predictions']:
        with open(os.path.join(directory, entry['path'])) as handle:
            prediction = json.load(handle)
        event = events[prediction['case_id']['event']]
        cell = cells[event['cell']]
        pin, edge, state, stored = event_inputs(event, cell)
        slew_ns, load_pf = prediction['slew_s'] * 1e9, prediction['load_f'] * 1e12
        charge, peak, peak_time = model_summary(prediction['points'])
        row = {'case': entry['path'], 'event': event['id'], 'cell': event['cell'][len(CELL_PREFIX):],
               'pin': pin, 'edge': edge, 'slew_ns': slew_ns, 'load_pf': load_pf,
               'model_charge_c': charge, 'model_peak_a': peak, 'model_peak_time_s': peak_time}
        for convention in ('half', 'rise'):
            rough_charge, width, changes = pulses.event_pulse(cell, pin, edge, state, stored, slew_ns,
                                                              load_pf, convention)
            row[convention] = {'charge_c': rough_charge, 'peak_a': 2 * rough_charge / width,
                               'peak_time_s': width / 2, 'outputs': changes}
        rows.append(row)
    summary = {}
    for convention in ('half', 'rise'):
        for group, selected in (('output changes', [r for r in rows if r[convention]['outputs']]),
                                ('no output change', [r for r in rows if not r[convention]['outputs']])):
            if not selected:
                continue
            charge_errors = [abs(r[convention]['charge_c'] - r['model_charge_c']) for r in selected]
            scale = [max(abs(r['model_charge_c']), 1e-18) for r in selected]
            summary[f'{convention} / {group}'] = {
                'cases': len(selected),
                'charge_error_relative': quantiles([e / s for e, s in zip(charge_errors, scale)]),
                'charge_error_fc': quantiles([e * 1e15 for e in charge_errors]),
                'peak_ratio': quantiles([r[convention]['peak_a'] / r['model_peak_a'] if r['model_peak_a'] else 0.0
                                         for r in selected]),
                'peak_time_error_ps': quantiles([abs(r[convention]['peak_time_s'] - r['model_peak_time_s']) * 1e12
                                                 for r in selected]),
            }
    total = {convention: (sum(r[convention]['charge_c'] for r in rows), sum(r['model_charge_c'] for r in rows))
             for convention in ('half', 'rise')}
    result = {'format': 'droop-cpu-droop-step1-comparison-v1', 'cases': len(rows),
              'total_charge_rough_vs_model_c': total, 'summary': summary, 'rows': rows}
    with open(out, 'x') as handle:
        json.dump(result, handle, indent=1)
        handle.write('\n')
    for key, value in summary.items():
        print(key, json.dumps({k: (v if not isinstance(v, dict) else {x: round(y, 4) for x, y in v.items()})
                               for k, v in value.items()}))
    print('total charge rough/model:', {k: round(a / b, 4) for k, (a, b) in total.items()})


if __name__ == '__main__':
    main(sys.argv)
