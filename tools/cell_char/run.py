"""Command line for CPU droop step 5 (docs/development/cpu-droop-step5-design.md).

  plan     TALLY_JSON SOURCES_JSON OUT_DIR CELL [CELL ...] [--grid GRID_JSON]
           [--also TALLY_JSON:CELL[,CELL...]] ... [--reuse PLAN_DIR] ...
           Event classes of the named cells from a step-4 tally, their grids, and
           ngspice decks (every grid point at level 0, grid corners also at level 1).
           GRID_JSON may set {"points": {class key: points per axis, or
           [slew points, load points]}} and
           {"exclude": {class key: reason}} (classes left to rough pulses).
           --also adds the named cells' classes from another tally; --reuse copies
           an earlier plan's classes and axes unchanged (their decks are written
           again with this tool's deck rules). A tally entry's "variant" (such as
           "accepted range") keeps classes apart that share a class key.
  simulate RUN_DIR [--workers N]
           Run every deck that has no status.json yet (calibration and tool checks only).
  adopt    PLAN_DIR EARLIER_PLAN_DIR
           Copy the finished results (status, log, trace) of every deck that is byte
           for byte a deck of an earlier, simulated calibration plan, so `simulate`
           runs only the new decks; adopt-record.json lists what was copied.
  build    PLAN_DIR OUT_DIR [--rail vdd|vss] [--skip-variants] [--leave-out LEAVE_JSON]
           Check every trace, the numerical precision, the curve storage and the
           grid density; write the curve tables and build-report.json. --rail
           picks the current: vdd (default) the supply current drawn from VPWR,
           vss the current the cell sends into VGND (step 7). --skip-variants
           leaves out every class with a variant; LEAVE_JSON ({"classes": [{"key",
           "variant", "reason"}]}) names more classes to leave out. Left-out
           classes are neither checked nor tabled, and the tables list them.

  toolcheck-plan SOURCES_JSON MANIFEST_JSON POINTS_JSON OUT_DIR
           Decks for accepted-model events at the listed points
           ([{"event": id, "slew_s": s, "load_f": f}, ...]); the accepted
           manifest gives each event's cell, pins and states.
  toolcheck CHECK_DIR CPU_DROOP_BIN MODEL_DIR
           Compare the accepted model's curve at each point (from `cpu_droop curve`)
           with the tool's trace, using the accepted limits.

  freeze   PLAN_DIR BUILD_DIR[,BUILD_DIR] OUT_DIR --sources SOURCES_JSON --seed N --extra ID[,ID...]
           --commit SHA [--only RAIL=CELL[,CELL...]] [--design PATH]
           Draw the held-out points (two per class, four for the --extra
           classes), save the predictions, write the reference decks (levels 0
           and 1) and contract.json. Refuses a build whose checks did not pass.
           With one build per rail, every point is checked on each rail; --only
           limits a rail to the named cells' classes.
  check    FREEZE_DIR
           After the user-approved run of FREEZE_DIR's decks: validate each
           reference, apply the precision rule, compare the saved predictions
           and write check-report.json (PASS, FAIL or INVALID).

  merge-tables OUT_DIR TABLES_DIR [TABLES_DIR ...]
           One table set holding every class of the given sets, in order (class
           ids renumbered), and every class they leave out; merge-record.json
           names each source set's hashes.
  same-curves TABLES_DIR OTHER_DIR OUT_JSON
           For every class (key and variant) in both sets: whether its axes and
           curves are identical, and the largest curve difference (step 7's tool
           check against the tables already in use). Exits 1 unless all match.

Run from the tools/ folder: python3 -B -m cell_char.run ...
SOURCES_JSON names the Liberty file, the device-model includes and each cell's
netlist (paths relative to the JSON file), with their SHA-256.
"""

import concurrent.futures
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time

import numpy as np

from cpu_droop import liberty
from . import deck, raw, signal, table

FORMAT_PLAN = 'droop-cell-char-plan-v1'
TIMEOUT_S = 900
# Settling: current spread inside the quiet windows before and after the event.
QUIET_SPREAD_A = 1e-6
LOW_V, HIGH_V = 0.2, 1.6
# A rail's current in a trace and its sign: VDD is the current drawn from the 1.8 V
# source; VSS is the current the cell sends into ground (V_VGND also carries VNB's).
RAILS = {'vdd': ('i(v_vpwr)', -1.0), 'vss': ('i(v_vgnd)', 1.0)}


def sha256(path):
    with open(path, 'rb') as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def read_json(path):
    with open(path) as handle:
        return json.load(handle)


def read_text(path):
    with open(path) as handle:
        return handle.read()


def write_new(path, payload):
    with open(path, 'x') as handle:
        json.dump(payload, handle, indent=1)
        handle.write('\n')


def load_sources(path):
    """Check every source file's hash; return the parsed sources with absolute paths.

    `models` are included in every deck in order, `companions` are files the
    models include themselves, and `cells` maps each cell to its netlist.
    """
    with open(path) as handle:
        sources = json.load(handle)
    base = os.path.dirname(os.path.abspath(path))
    files = [sources['liberty']] + sources['models'] + sources['companions'] + list(sources['cells'].values())
    for entry in files:
        entry['abs'] = os.path.normpath(os.path.join(base, entry['path']))
        if sha256(entry['abs']) != entry['sha256']:
            raise ValueError(f'{entry["path"]}: hash differs from the sources file')
    return sources


def stage_sources(sources, out):
    """Copy the model files and netlists into OUT/sources; return their deck-relative paths."""
    staged = {}
    for entry in sources['models'] + sources['companions'] + list(sources['cells'].values()):
        target = os.path.join(out, 'sources', entry['stage'])
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copyfile(entry['abs'], target)
        staged[entry['stage']] = os.path.join('..', '..', 'sources', entry['stage'])
    return staged


def event_of(key):
    cell, pin, edge, before, stored = json.loads(key)
    return {'cell': cell, 'pin': pin, 'edge': edge, 'before': dict(before), 'stored': stored}


def class_axes(entry, points):
    """Slew and load axes (s, F) of a tally entry; `points` is per axis or [slew points, load points]."""
    slew_points, load_points = points if isinstance(points, list) else (points, points)
    return (table.axis(entry['slew_ns'][0] * 1e-9, entry['slew_ns'][1] * 1e-9, slew_points),
            table.axis(entry['load_pf'][0] * 1e-12, entry['load_pf'][1] * 1e-12, load_points))


def take_options(argv, names):
    """(argv without the named options, {name: [values in order]}); each option takes one value."""
    rest, found = [], {name: [] for name in names}
    k = 0
    while k < len(argv):
        if argv[k] in names:
            if k + 1 >= len(argv):
                raise SystemExit(f'{argv[k]} needs a value')
            found[argv[k]].append(argv[k + 1])
            k += 2
        else:
            rest.append(argv[k])
            k += 1
    return rest, found


def tally_classes(tally, cells, excluded):
    """[(key, entry)] of the named cells' classes, largest charge first within each cell."""
    keys = sorted((key for key in tally if json.loads(key)[0] in cells and key not in excluded),
                  key=lambda key: (json.loads(key)[0], -abs(tally[key]['charge_c']), key))
    return [(key, tally[key]) for key in keys]


def plan(argv):
    argv, options = take_options(argv, ('--grid', '--also', '--reuse'))
    grid = {'points': {}, 'exclude': {}}
    for path in options['--grid']:
        with open(path) as handle:
            grid.update(json.load(handle))
    tally_path, sources_path, out = argv[:3]
    cells = set(argv[3:])
    sources = load_sources(sources_path)
    _, library = liberty.load(sources['liberty']['abs'])
    digests = {e['stage'] if 'stage' in e else 'liberty': e['sha256']
               for e in [sources['liberty']] + sources['models'] + sources['companions'] + list(sources['cells'].values())}
    # Reused classes keep their key, event, expected outputs and axes; their sources must be the same files.
    specs, reused = [], []
    for folder in options['--reuse']:
        old = read_json(os.path.join(folder, 'plan.json'))
        for stage, digest in old['source_files_sha256'].items():
            if stage in digests and digests[stage] != digest:
                raise SystemExit(f'{folder}: {stage} differs from this sources file')
        for entry in old['classes']:
            if old['source_files_sha256'].get(sources['cells'][entry['event']['cell']]['stage']) is None:
                raise SystemExit(f'{folder}: its plan does not pin {entry["event"]["cell"]}')
            specs.append({k: entry[k] for k in ('key', 'event', 'expected', 'tally', 'slews_s', 'loads_f')}
                         | ({'variant': entry['variant']} if entry.get('variant') else {}))
        reused.append({'plan_sha256': sha256(os.path.join(folder, 'plan.json')), 'classes': len(old['classes'])})
    tallies = [(tally_path, cells)]
    for item in options['--also']:
        path, names = item.rsplit(':', 1)
        tallies.append((path, set(names.split(','))))
    for path, names in tallies:
        with open(path) as handle:
            tally = json.load(handle)
        for key, entry in tally_classes(tally, names, grid['exclude']):
            event = event_of(key)
            slews, loads = class_axes(entry, grid['points'].get(key, table.POINTS))
            specs.append({'key': key, 'event': event, 'expected': deck.expected_outputs(library[event['cell']], event),
                          'tally': {k: entry[k] for k in ('count', 'charge_c', 'slew_ns', 'load_pf')},
                          'slews_s': slews, 'loads_f': loads}
                         | ({'variant': entry['variant']} if entry.get('variant') else {}))
    identities = [(spec['key'], spec.get('variant')) for spec in specs]
    if len(identities) != len(set(identities)):
        raise SystemExit('a class (key and variant) appears twice')
    os.mkdir(out)
    staged = stage_sources(sources, out)
    model_includes = [staged[entry['stage']] for entry in sources['models']]
    classes, jobs = [], []
    for number, spec in enumerate(specs):
        event = spec['event']
        cell = library[event['cell']]
        netlist = sources['cells'][event['cell']]
        ports = deck.subckt_ports(read_text(netlist['abs']), event['cell'])
        slews, loads = spec['slews_s'], spec['loads_f']
        classes.append({'id': number, **spec})
        corners = {(i, j) for i in (0, len(slews) - 1) for j in (0, len(loads) - 1)}
        for i, slew in enumerate(slews):
            for j, load in enumerate(loads):
                for level in ((0, 1) if (i, j) in corners else (0,)):
                    name = f'c{number:02d}-s{i}-l{j}-L{level}'
                    folder = os.path.join(out, 'jobs', name)
                    os.makedirs(folder)
                    text = deck.deck(cell, ports, model_includes + [staged[netlist['stage']]], event, slew, load, level)
                    with open(os.path.join(folder, 'deck.cir'), 'x') as handle:
                        handle.write(text)
                    jobs.append({'name': name, 'class': number, 'slew_index': i, 'load_index': j, 'level': level,
                                 'slew_s': slew, 'load_f': load})
    write_new(os.path.join(out, 'plan.json'), {
        'format': FORMAT_PLAN, 'tally_sha256': sha256(tally_path), 'sources_sha256': sha256(sources_path),
        'also_tallies': [{'tally_sha256': sha256(path), 'cells': sorted(names)} for path, names in tallies[1:]],
        'reused_plans': reused,
        'source_files_sha256': digests,
        'deck_rules': {'origin_s': deck.ORIGIN_S, 'stop_s': deck.STOP_S, 'levels_max_step_s': deck.LEVELS,
                       'slew_fraction': deck.SLEW_FRACTION, 'options': deck.OPTIONS},
        'curve_window_s': [signal.START_S, signal.END_S], 'bin_s': signal.BIN_S, 'grid': grid,
        'classes': classes, 'jobs': jobs})
    print(f'{len(classes)} classes, {len(jobs)} decks in {out}')


def tool_identity():
    """The commit of this tool and whether its tracked files have uncommitted changes."""
    here = os.path.dirname(os.path.abspath(__file__))
    commit = subprocess.run(['git', '-C', here, 'rev-parse', 'HEAD'], capture_output=True, text=True)
    status = subprocess.run(['git', '-C', here, 'status', '--porcelain', '--untracked-files=no'],
                            capture_output=True, text=True)
    if commit.returncode != 0 or status.returncode != 0:
        return {'commit': None, 'tracked_files_clean': False}
    return {'commit': commit.stdout.strip(), 'tracked_files_clean': not status.stdout.strip()}


def ngspice_identity():
    path = shutil.which('ngspice')
    version = subprocess.run([path, '--version'], capture_output=True, text=True).stdout
    return {'path_basename': os.path.basename(path), 'sha256': sha256(os.path.realpath(path)),
            'version': [line.strip() for line in version.splitlines() if 'ngspice-' in line][:1]}


def run_one(folder):
    started = time.time()
    with open(os.path.join(folder, 'run.log'), 'x') as log:
        try:
            result = subprocess.run(['ngspice', '-b', 'deck.cir'], cwd=folder, stdout=log, stderr=subprocess.STDOUT,
                                    timeout=TIMEOUT_S)
            code, timed_out = result.returncode, False
        except subprocess.TimeoutExpired:
            code, timed_out = None, True
    status = {'returncode': code, 'timed_out': timed_out, 'seconds': round(time.time() - started, 3),
              'trace': os.path.exists(os.path.join(folder, 'trace.raw'))}
    write_new(os.path.join(folder, 'status.json'), status)
    return os.path.basename(folder), status


def simulate(argv):
    folder = argv[0]
    workers = int(argv[argv.index('--workers') + 1]) if '--workers' in argv else 6
    jobs_dir = os.path.join(folder, 'jobs')
    names = sorted(os.listdir(jobs_dir))
    frozen = os.path.exists(os.path.join(folder, 'contract.json'))
    started = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())
    if frozen:
        # A held-out folder runs once, with the simulator its contract records.
        if os.path.exists(os.path.join(folder, 'run-started.json')) or any(
                os.path.exists(os.path.join(jobs_dir, name, 'status.json')) for name in names):
            raise SystemExit('a held-out folder runs once: it has already started, so it is not resumed')
        identity = ngspice_identity()
        if identity != read_json(os.path.join(folder, 'contract.json'))['ngspice']:
            raise SystemExit(f'ngspice {identity} is not the one the contract records')
        write_new(os.path.join(folder, 'run-started.json'), {'started_utc': started, 'tool': tool_identity()})
    pending = [os.path.join(jobs_dir, name) for name in names
               if not os.path.exists(os.path.join(jobs_dir, name, 'status.json'))]
    identity_path = os.path.join(folder, 'ngspice.json')
    if not os.path.exists(identity_path):
        write_new(identity_path, ngspice_identity())
    print(f'{len(pending)} decks to run on {workers} workers', flush=True)
    failures = 0
    with concurrent.futures.ThreadPoolExecutor(workers) as pool:
        for done, (name, status) in enumerate(pool.map(run_one, pending), 1):
            if status['returncode'] != 0 or not status['trace']:
                failures += 1
                print(f'FAILED {name}: {status}', flush=True)
            if done % 25 == 0 or done == len(pending):
                print(f'{done}/{len(pending)} done, {failures} failed', flush=True)
    if frozen:
        write_new(os.path.join(folder, 'run.json'), {
            'started_utc': started, 'ended_utc': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
            'workers': workers, 'decks': len(pending), 'failures': failures, 'tool': tool_identity()})


def native(folder, rail='vdd'):
    """(relative-time signal of the rail's current, {vector: array}) for one job."""
    data = raw.read(os.path.join(folder, 'trace.raw'))
    t = data['time'] - deck.ORIGIN_S
    vector, sign = RAILS[rail]
    if vector not in data:
        raise ValueError(f'{folder}: the trace has no {vector}')
    return (t, sign * data[vector]), data


def validate(job_folder, entry, rails=('vdd',)):
    """Problems with one trace: expected logic before/after and quiet current on each rail."""
    (t, _), data = native(job_folder, rails[0])
    problems = []
    for name, (before, after) in entry['expected'].items():
        voltage = data[f'v(out_{name.lower()})']
        for label, when, level in (('before', -1e-9, before), ('after', signal.END_S, after)):
            v = float(np.interp(when, t, voltage))
            if (level and v < HIGH_V) or (not level and v > LOW_V):
                problems.append(f'{name} {label} the event is {v:.3f} V, expected {"high" if level else "low"}')
    currents = {rail: native(job_folder, rail)[0][1] for rail in rails}
    for label, lo, hi in (('before', signal.START_S - 1e-9, signal.START_S),
                          ('after', signal.END_S - signal.QUIESCENT_S, signal.END_S)):
        inside = (t >= lo) & (t <= hi)
        if inside.sum() < 2:
            problems.append(f'no samples in the quiet window {label} the event')
            continue
        for rail, current in currents.items():
            if np.ptp(current[inside]) > QUIET_SPREAD_A:
                name = 'current' if rail == 'vdd' else f'{rail} current'
                problems.append(f'{name} not quiet {label} the event (spread {np.ptp(current[inside]):.3e} A)')
    return problems


def identity(entry):
    """A class's identity: its key and its variant (None for none)."""
    return entry['key'] if 'key' in entry else entry['class_key'], entry.get('variant')


def build(argv):
    skip_variants = '--skip-variants' in argv
    argv = [arg for arg in argv if arg != '--skip-variants']
    argv, options = take_options(argv, ('--rail', '--leave-out'))
    plan_dir, out = argv[:2]
    rail = options['--rail'][-1] if options['--rail'] else 'vdd'
    if rail not in RAILS:
        raise SystemExit(f'--rail must be one of {sorted(RAILS)}')
    with open(os.path.join(plan_dir, 'plan.json')) as handle:
        the_plan = json.load(handle)
    left_out = {}
    for path in options['--leave-out']:
        for item in read_json(path)['classes']:
            left_out[(item['key'], item.get('variant'))] = item['reason']
    unknown = sorted(set(left_out) - {identity(entry) for entry in the_plan['classes']}, key=str)
    if unknown:
        raise SystemExit(f'--leave-out names classes the plan does not have: {unknown[:3]}')
    if skip_variants:
        for entry in the_plan['classes']:
            if entry.get('variant'):
                left_out.setdefault(identity(entry), f'variant {entry["variant"]!r} (--skip-variants)')
    built = [entry for entry in the_plan['classes'] if identity(entry) not in left_out]
    os.mkdir(out)
    report = {'format': 'droop-cell-char-build-v1', 'plan_sha256': sha256(os.path.join(plan_dir, 'plan.json')),
              'rail': rail, 'left_out': [{'key': key, 'variant': variant, 'reason': reason}
                                         for (key, variant), reason in left_out.items()],
              'invalid': [], 'precision': [], 'storage': [], 'grid_density': [], 'classes': []}
    curves_by_class = {}
    for entry in built:
        n, m = len(entry['slews_s']), len(entry['loads_f'])
        curves = [[None] * m for _ in range(n)]
        natives = {}
        for job in (j for j in the_plan['jobs'] if j['class'] == entry['id'] and j['level'] == 0):
            folder = os.path.join(plan_dir, 'jobs', job['name'])
            status_path = os.path.join(folder, 'status.json')
            if not os.path.exists(status_path):
                report['invalid'].append({'job': job['name'], 'problems': ['not run']})
                continue
            status = read_json(status_path)
            if status['returncode'] != 0 or not status['trace']:
                report['invalid'].append({'job': job['name'], 'problems': [f'ngspice failed: {status}']})
                continue
            problems = validate(folder, entry, (rail,))
            if problems:
                report['invalid'].append({'job': job['name'], 'problems': problems})
                continue
            trace, _ = native(folder, rail)
            means = signal.bins(trace)
            stored = signal.compare(signal.step_signal(means), trace)
            report['storage'].append({'job': job['name'], 'worst': stored['worst'], 'ratio': stored['worst_ratio']})
            curves[job['slew_index']][job['load_index']] = means
            natives[(job['slew_index'], job['load_index'])] = trace
        for job in (j for j in the_plan['jobs'] if j['class'] == entry['id'] and j['level'] == 1):
            fine = os.path.join(plan_dir, 'jobs', job['name'])
            key = (job['slew_index'], job['load_index'])
            if key not in natives or not os.path.exists(os.path.join(fine, 'trace.raw')):
                report['invalid'].append({'job': job['name'], 'problems': ['no usable level-1 or level-0 pair']})
                continue
            fine_trace, _ = native(fine, rail)
            result = signal.compare(natives[key], fine_trace)
            report['precision'].append({'job': job['name'], 'worst': result['worst'], 'ratio': result['worst_ratio'],
                                        'timing_status': result['timing_status']})
        complete = all(curve is not None for row in curves for curve in row)
        if complete:
            for (i, j), around in table.left_out(entry['slews_s'], entry['loads_f']):
                predicted = table.predict_left_out(curves, entry['slews_s'], entry['loads_f'], i, j, around)
                result = signal.compare(signal.step_signal(predicted), natives[(i, j)])
                report['grid_density'].append({'class': entry['id'], 'point': [i, j], 'ratios': result['ratios'],
                                               'worst': result['worst'], 'ratio': result['worst_ratio'],
                                               'timing_status': result['timing_status']})
            curves_by_class[entry['id']] = curves
        report['classes'].append({'id': entry['id'], 'key': entry['key'], 'complete': complete,
                                  'charge_per_point_c': [[float(c.sum() * signal.BIN_S) if c is not None else None
                                                          for c in row] for row in curves]})
    precision_worst = max((p['ratio'] for p in report['precision']), default=None)
    storage_worst = max((s['ratio'] for s in report['storage']), default=None)
    density_worst = max((d['ratio'] for d in report['grid_density']), default=None)
    report['summary'] = {
        'invalid_traces': len(report['invalid']),
        'precision_worst_ratio': precision_worst, 'precision_limit': 0.1,
        'storage_worst_ratio': storage_worst, 'storage_limit': 0.1,
        'grid_density_worst_ratio': density_worst, 'grid_density_limit': 1.0,
        'grid_density_failures': sum(d['ratio'] > 1.0 for d in report['grid_density']),
        'unresolved_timing': sum(d['timing_status'] == 'unresolved' for d in report['grid_density']),
        'complete_classes': len(curves_by_class), 'classes': len(built), 'left_out_classes': len(left_out)}
    write_new(os.path.join(out, 'build-report.json'), report)
    if len(curves_by_class) == len(built):
        classes = []
        for entry in built:
            event = entry['event']
            classes.append({'key': {'cell': event['cell'], 'pin': event['pin'], 'edge': event['edge'],
                                    'before': event['before'], 'stored': event['stored'],
                                    'class_key': entry['key']}
                                   | ({'variant': entry['variant']} if entry.get('variant') else {}),
                            'slews_s': entry['slews_s'], 'loads_f': entry['loads_f'],
                            'curves': curves_by_class[entry['id']]})
        bins = int(round((signal.END_S - signal.START_S) / signal.BIN_S))
        table.write(os.path.join(out, 'tables'), classes, signal.START_S, signal.BIN_S, bins, rail,
                    {'left_out': report['left_out']} if left_out else None)
    print(json.dumps(report['summary'], indent=1))


def adopt(argv):
    plan_dir, earlier = argv[:2]
    by_deck = {}
    for name in sorted(os.listdir(os.path.join(earlier, 'jobs'))):
        folder = os.path.join(earlier, 'jobs', name)
        status_path = os.path.join(folder, 'status.json')
        if os.path.exists(status_path) and os.path.exists(os.path.join(folder, 'trace.raw')):
            by_deck.setdefault(sha256(os.path.join(folder, 'deck.cir')), folder)
    copied = []
    for job in read_json(os.path.join(plan_dir, 'plan.json'))['jobs']:
        folder = os.path.join(plan_dir, 'jobs', job['name'])
        source = by_deck.get(sha256(os.path.join(folder, 'deck.cir')))
        if source is None or os.path.exists(os.path.join(folder, 'status.json')):
            continue
        for name in ('run.log', 'trace.raw', 'status.json'):  # status last: it marks the job done
            if os.path.exists(os.path.join(source, name)):
                shutil.copyfile(os.path.join(source, name), os.path.join(folder, name))
        copied.append({'job': job['name'], 'from': os.path.basename(source)})
    write_new(os.path.join(plan_dir, 'adopt-record.json'), {
        'format': 'droop-cell-char-adopt-v1', 'earlier_plan_sha256': sha256(os.path.join(earlier, 'plan.json')),
        'earlier_ngspice': read_json(os.path.join(earlier, 'ngspice.json')), 'copied': copied})
    if not os.path.exists(os.path.join(plan_dir, 'ngspice.json')):
        shutil.copyfile(os.path.join(earlier, 'ngspice.json'), os.path.join(plan_dir, 'ngspice.json'))
    print(f'{len(copied)} of {len(read_json(os.path.join(plan_dir, "plan.json"))["jobs"])} decks adopted')


HELD_OUT_PER_CLASS, HELD_OUT_EXTRA = 2, 4
HELD_OUT_MARGIN = 0.25    # share of the local grid spacing kept clear around grid values


def build_passed(summary):
    def within(value, limit):  # a build that leaves every class out has nothing to measure
        return value <= limit if value is not None else summary['classes'] == 0
    return (summary['invalid_traces'] == 0 and summary['complete_classes'] == summary['classes']
            and within(summary['precision_worst_ratio'], summary['precision_limit'])
            and within(summary['storage_worst_ratio'], summary['storage_limit'])
            and summary['grid_density_failures'] == 0 and summary['unresolved_timing'] == 0)


def draw(axis, rng):
    """A value inside the axis, away from its grid values (in log space for ratio-spaced axes)."""
    if len(axis) == 1:
        return axis[0]
    values = np.array(axis)
    by_ratio = values[0] > 0 and not np.allclose(np.diff(values), values[1] - values[0], rtol=1e-9, atol=0.0)
    space = np.log(values) if by_ratio else values
    while True:
        x = rng.uniform(space[0], space[-1])
        k = min(int(np.searchsorted(space, x, side='right')), len(space) - 1)
        gap = space[k] - space[k - 1]
        if min(x - space[k - 1], space[k] - x) >= HELD_OUT_MARGIN * gap:
            return float(np.exp(x) if by_ratio else x)


def freeze(argv):
    plan_dir, build_dirs, out = argv[:3]
    options = dict(zip(argv[3::2], argv[4::2]))
    seed, commit = int(options['--seed']), options['--commit']
    extra = {int(x) for x in options['--extra'].split(',')} if options.get('--extra') else set()
    with open(os.path.join(plan_dir, 'plan.json')) as handle:
        the_plan = json.load(handle)
    plan_digest = sha256(os.path.join(plan_dir, 'plan.json'))
    builds = {}
    for build_dir in build_dirs.split(','):
        report = read_json(os.path.join(build_dir, 'build-report.json'))
        if not build_passed(report['summary']):
            raise SystemExit(f'build checks did not pass: {report["summary"]}')
        if report['plan_sha256'] != plan_digest:
            raise SystemExit(f'{build_dir} was built from another plan')
        rail = report.get('rail', 'vdd')
        if rail in builds:
            raise SystemExit(f'two builds for rail {rail}')
        builds[rail] = (build_dir, table.read(os.path.join(build_dir, 'tables')))
    only = {}
    if options.get('--only'):
        rail, names = options['--only'].split('=', 1)
        if rail not in builds:
            raise SystemExit(f'--only names rail {rail}, which has no build')
        only[rail] = set(names.split(','))
        unknown = sorted(only[rail] - {entry['event']['cell'] for entry in the_plan['classes']})
        if unknown:
            raise SystemExit(f'--only names cells with no class in the plan: {unknown}')
    sources = the_plan['source_files_sha256']
    saved_by_rail = {rail: {identity(saved): saved for saved in tables['classes']} for rail, (_, tables) in builds.items()}
    os.mkdir(out)
    rng = np.random.default_rng(seed)
    points, jobs, not_checked = [], [], []
    os.makedirs(os.path.join(out, 'predictions'))
    for entry in the_plan['classes']:
        tabled = [rail for rail in sorted(builds) if identity(entry) in saved_by_rail[rail]]
        rails = [rail for rail in tabled if rail not in only or entry['event']['cell'] in only[rail]]
        if not rails:
            not_checked.append({'class': entry['id'], 'key': entry['key'], 'variant': entry.get('variant'),
                                'why': f'--only leaves out its rails {tabled}' if tabled else 'no build tables it'})
            continue
        for rail in rails:
            saved = saved_by_rail[rail][identity(entry)]
            if saved['slews_s'] != entry['slews_s'] or saved['loads_f'] != entry['loads_f']:
                raise SystemExit(f'class {entry["id"]}: its {rail} table has other axes than the plan')
        for _ in range(HELD_OUT_EXTRA if entry['id'] in extra else HELD_OUT_PER_CLASS):
            slew, load = draw(entry['slews_s'], rng), draw(entry['loads_f'], rng)
            number = len(points)
            point = {'point': number, 'class': entry['id'], 'key': entry['key'], 'slew_s': slew, 'load_f': load,
                     'expected': entry['expected'], 'rails': {}}
            if entry.get('variant'):
                point['variant'] = entry['variant']
            for rail in rails:
                saved = saved_by_rail[rail][identity(entry)]
                prediction = table.blend(saved['curves'], saved['slews_s'], saved['loads_f'], slew, load)
                name = f'predictions/h{number:02d}.bin' if rails == ['vdd'] else f'predictions/h{number:02d}-{rail}.bin'
                path = os.path.join(out, name)
                with open(path, 'xb') as handle:
                    handle.write(np.asarray(prediction, dtype='<f8').tobytes())
                point['rails'][rail] = {'prediction': name, 'prediction_sha256': sha256(path)}
            points.append(point)
    # Decks come from the calibration plan's staged sources and the same deck rules.
    sources_path = options['--sources']
    if sha256(sources_path) != the_plan['sources_sha256']:
        raise SystemExit('the sources file differs from the one the calibration plan used')
    srcs = load_sources(sources_path)
    _, library = liberty.load(srcs['liberty']['abs'])
    staged = stage_sources(srcs, out)
    model_includes = [staged[e['stage']] for e in srcs['models']]
    for point in points:
        event = the_plan['classes'][point['class']]['event']
        cell = library[event['cell']]
        netlist = srcs['cells'][event['cell']]
        ports = deck.subckt_ports(read_text(netlist['abs']), event['cell'])
        for level in (0, 1):
            name = f'h{point["point"]:02d}-L{level}'
            folder = os.path.join(out, 'jobs', name)
            os.makedirs(folder)
            with open(os.path.join(folder, 'deck.cir'), 'x') as handle:
                handle.write(deck.deck(cell, ports, model_includes + [staged[netlist['stage']]], event,
                                       point['slew_s'], point['load_f'], level))
            jobs.append({'name': name, 'deck_sha256': sha256(os.path.join(folder, 'deck.cir'))})
    contract = {
        'format': 'droop-cell-char-held-out-contract-v2',
        'design': options.get('--design', 'docs/development/cpu-droop-step5-design.md'),
        'tool_commit': commit, 'seed': seed, 'extra_classes': sorted(extra),
        'plan_sha256': plan_digest,
        'builds': {rail: {'build_report_sha256': sha256(os.path.join(folder, 'build-report.json')),
                          'tables_json_sha256': sha256(os.path.join(folder, 'tables', 'tables.json')),
                          'tables_bin_sha256': tables['bin_sha256'],
                          'cells': sorted(only[rail]) if rail in only else 'all',
                          'left_out': tables.get('left_out', [])}
                   for rail, (folder, tables) in builds.items()},
        'classes_not_checked': not_checked,
        'source_files_sha256': sources,
        'ngspice': read_json(os.path.join(plan_dir, 'ngspice.json')),
        'deck_rules': the_plan['deck_rules'], 'curve_window_s': the_plan['curve_window_s'], 'bin_s': the_plan['bin_s'],
        'limits': {'energy_share': signal.ENERGY_SHARE, 'integrated_share': signal.INTEGRATED_SHARE,
                   'peak_share': signal.PEAK_SHARE, 'peak_floor_a': signal.PEAK_FLOOR_A,
                   'averaging_s': signal.AVERAGE_S, 'timing_share': signal.TIMING_SHARE,
                   'timing_floor_s': signal.TIMING_FLOOR_S, 'quiescent_share': signal.QUIESCENT_SHARE,
                   'quiescent_floor_a': signal.QUIESCENT_FLOOR_A, 'charge_floor_c': signal.CHARGE_FLOOR_C,
                   'activity_floor_c': signal.ACTIVITY_FLOOR_C, 'baseline_factor': signal.BASELINE_FACTOR},
        'rules': ['Every deck runs once at levels 0 and 1; no retries, no resume, no replacement points.',
                  'A reference is invalid if ngspice fails, its output logic or the quiet windows of a checked rail '
                  'are wrong, or levels 0 and 1 differ by more than 0.1 of any allowance on a checked rail.',
                  'A valid point passes when, on every rail it lists, every ratio of the saved prediction against '
                  'the level-0 reference is at most 1.0; an active reference with unresolved timing is invalid.',
                  'Outcome: PASS if every point is valid and passes; FAIL if any valid point fails; otherwise '
                  'INVALID. Every point is reported.'],
        'points': points, 'jobs': jobs}
    write_new(os.path.join(out, 'contract.json'), contract)
    print(f'{len(points)} held-out points, {len(jobs)} decks; contract {sha256(os.path.join(out, "contract.json"))}')


def point_rails(point):
    """{rail: {'prediction', 'prediction_sha256'}}; contracts before step 7 have one VDD prediction."""
    if 'rails' in point:
        return point['rails']
    return {'vdd': {'prediction': point['prediction'], 'prediction_sha256': point['prediction_sha256']}}


def check(argv):
    folder = argv[0]
    with open(os.path.join(folder, 'contract.json')) as handle:
        contract = json.load(handle)
    # The run must have used the frozen decks and the recorded simulator.
    for job in contract['jobs']:
        if sha256(os.path.join(folder, 'jobs', job['name'], 'deck.cir')) != job['deck_sha256']:
            raise SystemExit(f'{job["name"]}: deck differs from the contract')
    if read_json(os.path.join(folder, 'ngspice.json')) != contract['ngspice']:
        raise SystemExit('the run used a different ngspice than the contract records')
    if not os.path.exists(os.path.join(folder, 'run.json')):
        raise SystemExit('the run did not finish (no run.json)')
    if read_json(os.path.join(folder, 'run.json')).get('decks') != len(contract['jobs']):
        raise SystemExit('the run record does not cover every deck of the contract')
    for stage, digest in contract.get('source_files_sha256', {}).items():
        if stage != 'liberty' and sha256(os.path.join(folder, 'sources', stage)) != digest:
            raise SystemExit(f'staged source {stage} differs from the contract')
    results = []
    for point in contract['points']:
        rails = point_rails(point)
        problems, traces = [], {}
        for level in (0, 1):
            job = os.path.join(folder, 'jobs', f'h{point["point"]:02d}-L{level}')
            status_path = os.path.join(job, 'status.json')
            status = read_json(status_path) if os.path.exists(status_path) else None
            if not status or status['returncode'] != 0 or not status['trace']:
                problems.append(f'level {level}: ngspice did not finish: {status}')
                continue
            problems += [f'level {level}: {p}' for p in validate(job, point, tuple(rails))]
            traces[level] = {rail: native(job, rail)[0] for rail in rails}
        per_rail = {}
        for rail, saved in rails.items():
            entry = {'precision_worst_ratio': None, 'ratios': None, 'worst': None, 'worst_ratio': None,
                     'reference_charge_c': None}
            per_rail[rail] = entry
            if problems:
                continue
            precision = signal.compare(traces[0][rail], traces[1][rail])
            entry['precision_worst_ratio'] = precision['worst_ratio']
            if precision['worst_ratio'] > 0.1:
                problems.append(f'{rail}: levels differ: {precision["worst"]} {precision["worst_ratio"]:.3f} of its '
                                'allowance')
                continue
            path = os.path.join(folder, saved['prediction'])
            if sha256(path) != saved['prediction_sha256']:
                raise SystemExit(f'{path} changed after the contract was written')
            with open(path, 'rb') as handle:
                prediction = np.frombuffer(handle.read(), dtype='<f8')
            result = signal.compare(signal.step_signal(prediction), traces[0][rail])
            if result['timing_status'] == 'unresolved':
                problems.append(f'{rail}: reference timing is unresolved')
            entry.update(ratios=result['ratios'], worst=result['worst'], worst_ratio=result['worst_ratio'],
                         reference_charge_c=result['charge_c'])
        ratios = [entry['worst_ratio'] for entry in per_rail.values()]
        worst_ratio = None if problems or None in ratios else max(ratios)
        status = 'invalid' if problems else ('pass' if worst_ratio <= 1.0 else 'fail')
        result = {'point': point['point'], 'class': point['class'], 'key': point['key'],
                  'slew_s': point['slew_s'], 'load_f': point['load_f'], 'status': status, 'problems': problems,
                  'worst_ratio': worst_ratio, 'rails': per_rail}
        if len(per_rail) == 1:  # the one rail's figures, as reports before step 7 gave them
            result.update({k: v for k, v in next(iter(per_rail.values())).items()})
            result['worst_ratio'] = worst_ratio
        results.append(result)
    statuses = [r['status'] for r in results]
    outcome = ('PASS' if all(s == 'pass' for s in statuses)
               else 'FAIL' if 'fail' in statuses else 'INVALID')
    write_new(os.path.join(folder, 'check-report.json'), {
        'format': 'droop-cell-char-held-out-check-v1', 'contract_sha256': sha256(os.path.join(folder, 'contract.json')),
        'checked_by': tool_identity(),
        'outcome': outcome, 'passed': statuses.count('pass'), 'failed': statuses.count('fail'),
        'invalid': statuses.count('invalid'),
        'worst_ratio': max((r['worst_ratio'] for r in results if r['worst_ratio'] is not None), default=None),
        'points': results})
    print(outcome, {s: statuses.count(s) for s in ('pass', 'fail', 'invalid')})


def merge_tables(argv):
    out, sources = argv[0], argv[1:]
    for folder in sources:
        report = os.path.join(os.path.dirname(os.path.abspath(folder)), 'build-report.json')
        if not os.path.exists(report) or not build_passed(read_json(report)['summary']):
            raise SystemExit(f'{folder}: its build did not pass its checks (or has no build-report.json)')
    sets = [table.read(folder) for folder in sources]
    grid = {(s['start_s'], s['step_s'], s['bins']) for s in sets}
    if len(grid) != 1:
        raise SystemExit(f'the table sets use different step grids: {sorted(grid)}')
    rails = {s.get('rail', 'vdd') for s in sets}
    if len(rails) != 1:
        raise SystemExit(f'the table sets are for different rails: {sorted(rails)}')
    keys = [(entry['class_key'], entry.get('variant')) for s in sets for entry in s['classes']]
    if len(keys) != len(set(keys)):
        raise SystemExit('a class appears in more than one table set')
    classes = []
    for s in sets:
        for entry in s['classes']:
            key = {k: entry[k] for k in ('cell', 'pin', 'edge', 'before', 'stored', 'class_key', 'variant') if k in entry}
            classes.append({'key': key, 'slews_s': entry['slews_s'], 'loads_f': entry['loads_f'],
                            'curves': entry['curves']})
    # Classes a set leaves to rough pulses stay left out (step 8): the events builder uses a
    # table where an event is inside its grid and the rough pulse elsewhere.
    # A class can be both tabled (in a narrow grid) and left out (elsewhere); merge-record.json lists
    # those, so it is never silent.
    left_out, reasons = [], {}
    for s in sets:
        for item in s.get('left_out', []):
            identity = (item['key'], item.get('variant'))
            if identity not in reasons:
                reasons[identity] = []
                left_out.append(dict(item))
            if item.get('reason') and item['reason'] not in reasons[identity]:
                reasons[identity].append(item['reason'])
    for item in left_out:
        item['reason'] = '; '.join(reasons[(item['key'], item.get('variant'))])
    seen = set(reasons)
    tabled_and_left_out = sorted({(key, variant) for key, variant in keys} & seen, key=str)
    start_s, step_s, bins = grid.pop()
    table.write(out, classes, start_s, step_s, bins, rails.pop(), {'left_out': left_out} if left_out else None)
    write_new(os.path.join(out, 'merge-record.json'), {
        'format': 'droop-cell-char-merge-v1',
        'sources': [{'tables_json_sha256': sha256(os.path.join(folder, 'tables.json')), 'tables_bin_sha256': s['bin_sha256'],
                     'classes': len(s['classes']), 'left_out': len(s.get('left_out', []))}
                    for folder, s in zip(sources, sets)],
        'tabled_and_left_out': [{'key': key, 'variant': variant} for key, variant in tabled_and_left_out]})
    print(f'{len(classes)} classes from {len(sets)} table sets')


def same_curves(argv):
    first, second, out = argv[:3]
    a, b = table.read(first), table.read(second)
    by_key = {(entry['class_key'], entry.get('variant')): entry for entry in b['classes']}
    rows = []
    for entry in a['classes']:
        other = by_key.get((entry['class_key'], entry.get('variant')))
        if other is None:
            continue
        same_axes = entry['slews_s'] == other['slews_s'] and entry['loads_f'] == other['loads_f']
        largest = None
        if same_axes:
            largest = max(float(np.max(np.abs(x - y))) for row_a, row_b in zip(entry['curves'], other['curves'])
                          for x, y in zip(row_a, row_b))
        rows.append({'class_key': entry['class_key'], 'variant': entry.get('variant'), 'same_axes': same_axes,
                     'largest_difference_a': largest, 'identical': same_axes and largest == 0.0})
    write_new(out, {'format': 'droop-cell-char-same-curves-v1',
                    'first': {'tables_json_sha256': sha256(os.path.join(first, 'tables.json')),
                              'bin_sha256': a['bin_sha256'], 'rail': a.get('rail', 'vdd')},
                    'second': {'tables_json_sha256': sha256(os.path.join(second, 'tables.json')),
                               'bin_sha256': b['bin_sha256'], 'rail': b.get('rail', 'vdd')},
                    'classes_compared': len(rows), 'all_identical': bool(rows) and all(r['identical'] for r in rows),
                    'classes': rows})
    print(f'{len(rows)} classes compared, {sum(r["identical"] for r in rows)} identical')
    if not rows or not all(r['identical'] for r in rows):
        sys.exit(1)


def accepted_event(manifest_event, cell):
    """An accepted manifest event in this tool's form (Liberty pin names, booleans)."""
    names = {pin.lower(): pin for pin in cell.inputs}
    q_before = manifest_event['q_before']
    return {'cell': manifest_event['cell'], 'pin': names[manifest_event['changed']], 'edge': manifest_event['edge'],
            'before': {names[entry['pin']]: entry['bit'] == 'high' for entry in manifest_event['before']},
            'stored': None if q_before is None else q_before == 'high'}


def toolcheck_plan(argv):
    sources_path, manifest_path, points_path, out = argv[:4]
    sources = load_sources(sources_path)
    _, library = liberty.load(sources['liberty']['abs'])
    with open(manifest_path) as handle:
        manifest_events = {entry['id']: entry for entry in json.load(handle)['events']}
    with open(points_path) as handle:
        points = json.load(handle)
    os.mkdir(out)
    staged = stage_sources(sources, out)
    model_includes = [staged[entry['stage']] for entry in sources['models']]
    jobs = []
    for number, point in enumerate(points):
        cell = library[manifest_events[point['event']]['cell']]
        event = accepted_event(manifest_events[point['event']], cell)
        netlist = sources['cells'][cell.name]
        ports = deck.subckt_ports(read_text(netlist['abs']), cell.name)
        name = f'p{number}-event{point["event"]}-L0'
        folder = os.path.join(out, 'jobs', name)
        os.makedirs(folder)
        with open(os.path.join(folder, 'deck.cir'), 'x') as handle:
            handle.write(deck.deck(cell, ports, model_includes + [staged[netlist['stage']]], event,
                                   point['slew_s'], point['load_f'], 0))
        jobs.append({'name': name, **point, 'event_detail': event, 'expected': deck.expected_outputs(cell, event)})
    write_new(os.path.join(out, 'plan.json'), {'format': 'droop-cell-char-toolcheck-plan-v1',
                                               'manifest_sha256': sha256(manifest_path),
                                               'sources_sha256': sha256(sources_path), 'jobs': jobs})
    print(f'{len(jobs)} decks in {out}')


def toolcheck(argv):
    folder, binary, model_dir = argv[:3]
    with open(os.path.join(folder, 'plan.json')) as handle:
        jobs = json.load(handle)['jobs']
    results = []
    for job in jobs:
        job_folder = os.path.join(folder, 'jobs', job['name'])
        problems = validate(job_folder, job)
        curve_path = os.path.join(job_folder, 'accepted-curve.json')
        subprocess.run([binary, 'curve', model_dir, str(job['event']), repr(job['slew_s']), repr(job['load_f']),
                        curve_path], check=True)
        with open(curve_path) as handle:
            points = np.array(json.load(handle)['points'])
        trace, _ = native(job_folder)
        result = signal.compare((points[:, 0], points[:, 1]), trace)
        results.append({'job': job['name'], 'event': job['event'], 'slew_s': job['slew_s'], 'load_f': job['load_f'],
                        'trace_problems': problems, 'ratios': result['ratios'], 'worst': result['worst'],
                        'worst_ratio': result['worst_ratio'], 'timing_status': result['timing_status'],
                        'tool_charge_c': result['charge_c'],
                        'accepted_charge_c': signal.integral((points[:, 0], points[:, 1]), signal.START_S,
                                                             signal.END_S)})
    passed = all(not r['trace_problems'] and r['worst_ratio'] <= 1.0 and r['timing_status'] != 'unresolved'
                 for r in results)
    write_new(os.path.join(folder, 'toolcheck-report.json'), {'format': 'droop-cell-char-toolcheck-v1',
                                                               'passed': passed, 'points': results})
    for r in results:
        print(r['job'], r['worst'], round(r['worst_ratio'], 3), r['trace_problems'] or '')
    print('PASS' if passed else 'FAIL')


def main(argv):
    commands = {'plan': plan, 'simulate': simulate, 'adopt': adopt, 'build': build, 'toolcheck-plan': toolcheck_plan,
                'toolcheck': toolcheck, 'freeze': freeze, 'check': check, 'merge-tables': merge_tables,
                'same-curves': same_curves}
    if len(argv) < 2 or argv[1] not in commands:
        print(__doc__)
        sys.exit(2)
    commands[argv[1]](argv[2:])


if __name__ == '__main__':
    main(sys.argv)
