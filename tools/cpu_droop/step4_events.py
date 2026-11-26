"""Step 4 (first half): turn the gate-level activity into timed current events.

Usage: python3 -B -m cpu_droop.step4_events LIBERTY MANIFEST EXTRACT_DIR STEP2_DIR OUT_JSON
           [--tables TABLES_DIR] [--tally TALLY_JSON] [--tally-model TALLY_JSON]
           [--ground-tables TABLES_DIR --ground-out GROUND_JSON]

Every recorded change of a cell input becomes one event in the window of the
clock edge it follows, at the edge time plus the pin's arrival time from timing
analysis (falling-edge clock arrivals are measured from the falling edge). A
cell's changes in one window are replayed in arrival order, so each event sees
the other inputs' states and the stored bit as they are at that moment.
Events of the five modelled cells use the accepted model when it has that
event and the slew and load are inside the cell's legal range. With --tables
(step 5's curve tables), events of a characterized class inside its grid use
those curves. All others use the rough triangle (library energy, 'half'
reading). Writes OUT_JSON in the format cpu_droop reads, plus a summary next to
it. --tally also writes, for every class of rough events, its count, charge and
slew and load range; --tally-model does the same for the accepted model's
events (variant "accepted range"; their charge is left at zero here).

Step 7 (--ground-out): every event also gets its ground side, at the cell's
VGND node of the extracted VSS grid (EXTRACT_DIR/vss-grid.sp), in a second
events file with rail_v 0. An event with a curve on VDD (accepted model or
table) uses its class's ground curve from --ground-tables (accepted-model
events the "accepted range" variant) when the slew and load are inside that
grid; every other event gets the rough triangles of VDD moved by the output
load's charge (step 8, pulses.ground_parts: less C*V for a rising output, more
for a falling one). An event with a curve on VDD but none on ground is
refused, unless the ground set lists its class as left out. Since the grid is
linear, the solver's "droop" on that file is the ground bounce.
"""

import collections
import json
import math
import os
import re
import sys

from . import liberty, pulses

HALF_PERIOD_PS = 50_000
WINDOW_PS = 10_000
STEP_PS = 1
PREFIX = 'sky130_fd_sc_hd__'


def plain(name):
    return name.replace('\\[', '[').replace('\\]', ']').replace('\\', '')


def read_tsv(path):
    with open(path) as handle:
        header = handle.readline().rstrip('\n').split('\t')
        return [dict(zip(header, line.rstrip('\n').split('\t'))) for line in handle]


def read_spef_caps(path):
    """Total wire capacitance (pF) per net from the SPEF (pin capacitance excluded)."""
    names, caps = {}, {}
    with open(path) as handle:
        in_map = False
        for line in handle:
            if line.startswith('*NAME_MAP'):
                in_map = True
                continue
            if in_map and line.startswith('*') and not line.startswith('*D_NET') and re.match(r'\*\d+ ', line):
                key, value = line.split(None, 1)
                names[key] = plain(value.strip())
                continue
            if line.startswith('*D_NET'):
                in_map = False
                _, net, cap = line.split()[:3]
                caps[names.get(net, plain(net))] = float(cap)
    return caps


def read_sinks(path, pin='VPWR'):
    """{instance: grid node} of every cell's `pin` from a write_pg_spice file."""
    sinks, pending = {}, None
    with open(path) as handle:
        for line in handle:
            match = re.match(rf'\* Sink for (.+)/{pin}\s*$', line)
            if match:
                pending = plain(match.group(1))
            elif pending and line.startswith('I'):
                sinks[pending] = line.split()[1]
                pending = None
    return sinks


def read_vcd(path, cells):
    """Return {instance: {var: [(time_ps, old, new), ...]}} for 1-bit cell variables."""
    codes = collections.defaultdict(list)
    scope = []
    changes = collections.defaultdict(lambda: collections.defaultdict(list))
    value = {}
    time = 0
    with open(path) as handle:
        for line in handle:
            if line.startswith('$scope'):
                scope.append(line.split()[2])
            elif line.startswith('$upscope'):
                scope.pop()
            elif line.startswith('$var'):
                fields = line.split()
                if fields[2] == '1' and len(scope) == 3 and scope[2] in cells:
                    codes[fields[3]].append((scope[2], fields[4]))
            elif line.startswith('#'):
                time = int(line[1:])
            elif line[:1] in '01xz' and len(line) > 1 and line[1] not in ' \n':
                new, code = line[0], line[1:].strip()
                if code in codes:
                    old = value.get(code, 'x')
                    value[code] = new
                    if old != new:
                        for instance, var in codes[code]:
                            changes[instance][var].append((time, old, new))
    return changes


def class_key(cell_name, pin, edge, state, stored):
    """Text key of an event class; step 5's tables use the same key."""
    return json.dumps([cell_name, pin, edge, sorted(state.items()), stored])


def _inside(axis, value):
    return value == axis[0] if len(axis) == 1 else axis[0] <= value <= axis[-1]


def replay(cell, variables, pin_row, counts):
    """Yield (window, edge_ps, inputs, stored bit, changes) for each clock-edge window of one instance.

    `variables` maps the instance's VCD variables to [(time_ps, old, new)];
    `pin_row(pin)` gives the pin's timing row (slews, arrivals). Changes are
    grouped by clock edge and timed by edge + arrival. `inputs` and the stored
    bit are their values just before the edge; `changes` are
    [(start_ps, pin, 'rise'|'fall', slew_ns)] in arrival order, without the
    changes at or after WINDOW_PS (counted as dropped). The step 6 block
    replays exactly these changes at transistor level.
    """
    stored_var = cell.sequential[0][1].args[0] if cell.sequential else None
    by_window = collections.defaultdict(list)
    for pin in (pin for pin in variables if pin in cell.inputs):
        for time, old, new in variables[pin]:
            if old in '01' and new in '01' and time >= HALF_PERIOD_PS:
                by_window[time // HALF_PERIOD_PS].append((pin, time, new))

    def value_at(var, time):
        current = 'x'
        for when, _, new in variables.get(var, []):
            if when > time:
                break
            current = new
        return current == '1'

    for window, window_changes in sorted(by_window.items()):
        edge_ps = window * HALF_PERIOD_PS
        state = {pin: value_at(pin, edge_ps - 1) for pin in cell.inputs}
        stored = value_at(stored_var, edge_ps - 1) if stored_var else None
        timed = []
        for pin, time, new in window_changes:
            row = pin_row(pin)
            edge = 'rise' if new == '1' else 'fall'
            arrival = row[f'arrival_{edge}_ns']
            # Untimed pins (the reset path is a false path) report no or an
            # infinite arrival; they keep their zero-delay time.
            if arrival and math.isfinite(float(arrival)):
                arrival_ps = float(arrival) * 1000
            else:
                arrival_ps = 0.0
                counts['untimed pin (zero-delay time used)'] += 1
            if arrival_ps >= HALF_PERIOD_PS:
                arrival_ps -= HALF_PERIOD_PS  # falling-edge clock arrivals
            slew = float(row[f'slew_{edge}_ns'] or 0.0)
            timed.append((time - edge_ps + arrival_ps, pin, edge, slew if math.isfinite(slew) else 0.0))
        kept = []
        for change in sorted(timed):
            if change[0] >= WINDOW_PS:
                counts['after the window (dropped)'] += 1
            else:
                kept.append(change)
        yield window, edge_ps, state, stored, kept


def tally_add(tally, key_text, variant, charge, slew_ns, load_pf, outputs):
    entry = tally.setdefault(key_text, {'count': 0, 'charge_c': 0.0, 'slew_ns': [math.inf, -math.inf],
                                        'load_pf': [math.inf, -math.inf], 'outputs': outputs})
    if variant:
        entry['variant'] = variant
    entry['count'] += 1
    entry['charge_c'] += charge
    entry['slew_ns'] = [min(entry['slew_ns'][0], slew_ns), max(entry['slew_ns'][1], slew_ns)]
    entry['load_pf'] = [min(entry['load_pf'][0], load_pf), max(entry['load_pf'][1], load_pf)]


def instance_events(cell_name, cell, node, variables, pin_row, loads, legal, model_events, counts,
                    tables=None, tally=None, model_tally=None, ground=None):
    """Yield (window, event) for one cell instance's recorded input changes.

    The changes come from `replay` and are taken in arrival order, so each
    event sees the other inputs and the stored bit as they are then. Events
    carry the cell type as their last element. `tables` maps a class key to
    (table id, slew axis, load axis); `tally` and `model_tally`, when given,
    collect the rough and the accepted-model events by class. `ground`, when
    given ({'tables': {(class key, variant): (id, slews, loads)}, 'node',
    'windows', 'counts'}), receives each event's ground side.
    """
    short = cell_name[len(PREFIX):] if cell_name.startswith(PREFIX) else cell_name
    for window, edge_ps, state, stored, timed in replay(cell, variables, pin_row, counts):
        for start_ps, pin, edge, slew_ns in timed:
            before = tuple(sorted((name.lower(), 'high' if value else 'low') for name, value in state.items()))
            q_before = None if stored is None else ('high' if stored else 'low')
            key = (cell_name, pin.lower(), edge, before, q_before)
            outputs = pulses.output_changes(cell, pin, edge, state, stored)
            event = None
            if key in model_events:
                output_load_f = loads.get(next(iter(cell.outputs)), 0.0) * 1e-12
                slew_s = slew_ns * 1e-9
                limits = legal[cell_name]
                if (limits['legal_slew']['minimum_s'] <= slew_s <= limits['legal_slew']['maximum_s']
                        and limits['legal_load']['minimum_f'] <= output_load_f <= limits['legal_load']['maximum_f']):
                    event = [node, start_ps * 1e-12, 'm', model_events[key], slew_s, output_load_f, short]
                    counts['model'] += 1
                else:
                    counts['model cell, outside its range (rough)'] += 1
            elif cell_name in legal:
                counts['model cell, event not modelled (rough)'] += 1
            first_output = next(iter(cell.outputs), None)  # cells without outputs have no load
            output_load_f = loads.get(first_output, 0.0) * 1e-12 if first_output else 0.0
            key_text = class_key(cell_name, pin, edge, state, stored)
            if event is None and tables and key_text in tables:
                table_id, slews, table_loads = tables[key_text]
                if _inside(slews, slew_ns * 1e-9) and _inside(table_loads, output_load_f):
                    event = [node, start_ps * 1e-12, 'c', table_id, slew_ns * 1e-9, output_load_f, short]
                    counts['characterized'] += 1
                else:
                    counts['characterized class, outside its grid (rough)'] += 1
            parts = changes = None
            if event is not None and event[2] == 'm' and model_tally is not None:
                tally_add(model_tally, key_text, 'accepted range', 0.0, slew_ns, output_load_f * 1e12, outputs)
            if event is None:
                parts, changes = pulses.event_parts(cell, pin, edge, state, stored, max(slew_ns, 1e-3), loads, 'half')
                if tally is not None:
                    tally_add(tally, key_text, None, sum(charge for charge, _ in parts), slew_ns,
                              output_load_f * 1e12, outputs)
                kept = [[node, start_ps * 1e-12, 't', charge, width, 0, short]
                        for charge, width in parts if charge != 0.0 and width > 0.0]
                for item in kept:
                    yield window, item
                counts['rough' if kept else 'zero-charge events'] += 1
                if len(kept) > 1:
                    counts['rough events with several outputs'] += 1
            else:
                yield window, event
            if ground is not None:
                ground_event = None
                if event is not None:
                    variant = 'accepted range' if event[2] == 'm' else None
                    found = ground['tables'].get((key_text, variant))
                    if found and _inside(found[1], slew_ns * 1e-9) and _inside(found[2], output_load_f):
                        ground_event = [ground['node'], start_ps * 1e-12, 'c', found[0], slew_ns * 1e-9,
                                        output_load_f, short]
                        ground['counts']['ground curve'] += 1
                    elif (key_text, variant) in ground.get('left_out', ()):
                        ground['counts']['curve on VDD, class left rough on ground'] += 1
                    else:
                        ground['counts']['curve on VDD, rough on ground'] += 1
                if ground_event is not None:
                    ground['windows'][window].append(ground_event)
                else:
                    if parts is None:
                        parts, changes = pulses.event_parts(cell, pin, edge, state, stored, max(slew_ns, 1e-3),
                                                            loads, 'half')
                    # Step 8: the supply triangle moved by the output load's charge (pulses.ground_parts).
                    kept = [[ground['node'], start_ps * 1e-12, 't', charge, width, 0, short]
                            for charge, width in pulses.ground_parts(parts, changes, loads)
                            if charge != 0.0 and width > 0.0]
                    ground['counts']['negative rough ground triangles'] += sum(1 for item in kept if item[3] < 0.0)
                    ground['windows'][window] += kept
                    ground['counts']['rough' if kept else 'zero-charge events'] += 1
            state[pin] = edge == 'rise'
            if cell.sequential and stored is not None and outputs:
                stored = outputs[next(iter(cell.outputs))] == 'rise'


def read_tables(folder):
    """{class key: (table id, slew axis, load axis)} from a VDD tables.json.

    Classes with a variant (step 7's curves for accepted-model events) are left
    out: on VDD those events keep the accepted model.
    """
    with open(os.path.join(folder, 'tables.json')) as handle:
        payload = json.load(handle)
    if payload.get('rail', 'vdd') != 'vdd':
        raise SystemExit(f'{folder}: not a VDD table set')
    return {entry['class_key']: (entry['id'], entry['slews_s'], entry['loads_f'])
            for entry in payload['classes'] if not entry.get('variant')}


def tables_identity(folder):
    """{'rail', 'bin_sha256'} of a table set: which current its curves are and which file holds them."""
    with open(os.path.join(folder, 'tables.json')) as handle:
        payload = json.load(handle)
    return {'rail': payload.get('rail', 'vdd'), 'bin_sha256': payload['bin_sha256']}


def check_tables(events, folder):
    """Refuse a table set other than the one the events file was built with (VDD and VSS sets of
    one plan have the same class ids and axes, so a swap would otherwise go unnoticed)."""
    recorded = events.get('tables')
    if recorded is None:  # events files from before step 7 record no table set
        return
    if folder is None:
        raise SystemExit(f'the events file was built with tables {recorded}; give that table set')
    if tables_identity(folder) != recorded:
        raise SystemExit(f'{folder} is {tables_identity(folder)}, not the events file\'s tables {recorded}')


def read_ground_tables(folder):
    """{(class key, variant or None): (table id, slew axis, load axis)} from a VSS tables.json."""
    with open(os.path.join(folder, 'tables.json')) as handle:
        payload = json.load(handle)
    if payload.get('rail') != 'vss':
        raise SystemExit(f'{folder}: not a VSS table set')
    return {(entry['class_key'], entry.get('variant')): (entry['id'], entry['slews_s'], entry['loads_f'])
            for entry in payload['classes']}


def ground_left_out(folder):
    """{(class key, variant or None)} the VSS table set leaves to rough pulses on purpose."""
    with open(os.path.join(folder, 'tables.json')) as handle:
        payload = json.load(handle)
    return {(item['key'], item.get('variant')) for item in payload.get('left_out', [])}


def main(argv):
    library_path, manifest_path, extract, step2, out = argv[1:6]
    options = dict(zip(argv[6::2], argv[7::2]))
    known = {'--tables', '--tally', '--tally-model', '--ground-tables', '--ground-out'}
    if set(options) - known or len(argv[6:]) % 2:
        raise SystemExit(f'unknown or incomplete options {argv[6:]}')
    if ('--ground-out' in options) != ('--ground-tables' in options):
        raise SystemExit('--ground-out and --ground-tables go together')
    tables = read_tables(options['--tables']) if '--tables' in options else None
    tally = {} if '--tally' in options else None
    model_tally = {} if '--tally-model' in options else None
    ground = None
    if '--ground-out' in options:
        ground = {'tables': read_ground_tables(options['--ground-tables']),
                  'left_out': ground_left_out(options['--ground-tables']), 'node': None,
                  'windows': collections.defaultdict(list), 'counts': collections.Counter(),
                  'sinks': read_sinks(os.path.join(extract, 'vss-grid.sp'), 'VGND')}
    _, library = liberty.load(library_path)
    with open(manifest_path) as handle:
        manifest = json.load(handle)
    legal = {cell['cell']: cell for cell in manifest['cells']}
    model_events = {}
    for event in manifest['events']:
        before = tuple(sorted((entry['pin'], entry['bit']) for entry in event['before']))
        model_events[(event['cell'], event['changed'], event['edge'], before, event['q_before'])] = event['id']
    instances = {row['inst']: row['cell'] for row in read_tsv(os.path.join(extract, 'insts.tsv'))}
    pins = {}
    for row in read_tsv(os.path.join(extract, 'pins.tsv')):
        instance, pin = row['pin'].rsplit('/', 1)
        pins[(instance, pin)] = row
    wire = read_spef_caps(os.path.join(extract, 'cpu.spef'))
    sinks = read_sinks(os.path.join(extract, 'vdd-grid.sp'))
    # Output load = wire capacitance + every receiving input pin's capacitance.
    receivers = collections.defaultdict(float)
    for (instance, pin), row in pins.items():
        if row['direction'] == 'input' and row['net']:
            receivers[row['net']] += library[instances[instance]].capacitance.get(pin, 0.0)
    load = {net: wire.get(net, 0.0) + receivers.get(net, 0.0) for net in set(wire) | set(receivers)}
    capacitance = collections.defaultdict(float)
    ground_capacitance = collections.defaultdict(float)
    for instance, cell in instances.items():
        if instance in sinks:
            capacitance[sinks[instance]] += sum(library[cell].capacitance.values()) * 1e-12
        # The ground grid gets the same stand-in, at each cell's VGND node.
        if ground is not None and instance in ground['sinks']:
            ground_capacitance[ground['sinks'][instance]] += sum(library[cell].capacitance.values()) * 1e-12
    changes = read_vcd(os.path.join(step2, 'activity.vcd'), set(instances))
    windows = collections.defaultdict(list)
    counts = collections.Counter()
    for instance, variables in changes.items():
        if instance not in sinks:
            counts['no grid attachment'] += 1
            continue
        cell_name = instances[instance]
        cell = library[cell_name]
        loads = {}
        for output in cell.outputs:
            row = pins.get((instance, output))
            loads[output] = load.get(row['net'], 0.0) if row and row['net'] else 0.0
        cell_ground = None
        if ground is not None:
            if instance in ground['sinks']:
                ground['node'] = ground['sinks'][instance]
                cell_ground = ground
            else:
                ground['counts']['no ground attachment'] += 1
        for window, event in instance_events(cell_name, cell, sinks[instance], variables,
                                             lambda pin, inst=instance: pins[(inst, pin)], loads,
                                             legal, model_events, counts, tables, tally, model_tally, cell_ground):
            windows[window].append(event)
    names = sorted(windows)
    if ground is not None and ground['counts']['curve on VDD, rough on ground']:
        raise SystemExit(f'{ground["counts"]["curve on VDD, rough on ground"]} events have a curve on VDD but '
                         'none on ground: the ground table set does not cover them')
    payload = {
        'format': 'droop-cpu-droop-events-v1', 'step_ps': STEP_PS, 'window_ps': WINDOW_PS, 'rail_v': pulses.VDD,
        **({'tables': tables_identity(options['--tables'])} if '--tables' in options else {}),
        'node_capacitance_f': dict(capacitance),
        'windows': [{'name': f'edge-{k:04d}-{"rise" if k % 2 else "fall"}', 'edge_ps': k * HALF_PERIOD_PS,
                     'events': windows[k]} for k in names],
    }
    with open(out, 'x') as handle:
        json.dump(payload, handle)
    summary = {'windows': len(names), 'events': sum(len(windows[k]) for k in names), 'counts': dict(counts),
               'nodes_with_capacitance': len(capacitance),
               'total_capacitance_f': sum(capacitance.values()),
               'max_start_ps': max((event[1] * 1e12 for k in names for event in windows[k]), default=0.0)}
    with open(out.replace('.json', '-summary.json'), 'x') as handle:
        json.dump(summary, handle, indent=1)
    if tally is not None:
        with open(options['--tally'], 'x') as handle:
            json.dump(tally, handle, indent=1)
    if model_tally is not None:
        with open(options['--tally-model'], 'x') as handle:
            json.dump(model_tally, handle, indent=1)
    if ground is not None:
        ground_out = options['--ground-out']
        payload = {
            'format': 'droop-cpu-droop-events-v1', 'step_ps': STEP_PS, 'window_ps': WINDOW_PS, 'rail_v': 0.0,
            'rail': 'vss', 'tables': tables_identity(options['--ground-tables']),
            'node_capacitance_f': dict(ground_capacitance),
            'windows': [{'name': f'edge-{k:04d}-{"rise" if k % 2 else "fall"}', 'edge_ps': k * HALF_PERIOD_PS,
                         'events': ground['windows'][k]} for k in names],
        }
        with open(ground_out, 'x') as handle:
            json.dump(payload, handle)
        ground_summary = {'windows': len(names), 'events': sum(len(ground['windows'][k]) for k in names),
                          'rough_ground_rule': 'supply triangle less C*V (rising output) or plus C*V (falling)',
                          'counts': dict(ground['counts']), 'nodes_with_capacitance': len(ground_capacitance),
                          'total_capacitance_f': sum(ground_capacitance.values())}
        with open(ground_out.replace('.json', '-summary.json'), 'x') as handle:
            json.dump(ground_summary, handle, indent=1)
        print(json.dumps(ground_summary, indent=1))
    print(json.dumps(summary, indent=1))


if __name__ == '__main__':
    main(sys.argv)
