"""Copy step 8's portable records into the evidence folder and write sha256.json and outside-git.json."""
import hashlib, json, os, shutil, sys
T8, OUT, ROUGH = sys.argv[1:4]
I = os.path.dirname(T8)
os.makedirs(OUT)
def sha(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 20), b''):
            h.update(chunk)
    return h.hexdigest()
def copy(src, dst):
    d = os.path.join(OUT, dst)
    os.makedirs(os.path.dirname(d), exist_ok=True)
    shutil.copyfile(src, d)
    text = open(d, 'rb').read()
    if b'/Users/' in text or b'/private/' in text:
        raise SystemExit(f'{dst}: holds a local path')
# Tables: inputs, plan, builds, merged sets, tool check.
for name in ('hotspot-tally.json', 'leave-out-vdd.json'):
    copy(f'{T8}/{name}', f'tables/inputs/{name}')
copy(f'{T8}/tables-1/plan.json', 'tables/plan.json')
copy(f'{T8}/tables-1/ngspice.json', 'tables/ngspice.json')
for rail in ('vdd', 'vss'):
    copy(f'{T8}/build-1-{rail}/build-report.json', f'tables/build-report-{rail}.json')
    copy(f'{T8}/build-1-{rail}/tables/tables.json', f'tables/build-tables-{rail}.json')
    copy(f'{T8}/tables-{rail}/tables.json', f'tables/merged-tables-{rail}.json')
    copy(f'{T8}/tables-{rail}/merge-record.json', f'tables/merge-record-{rail}.json')
    copy(f'{T8}/same-curves-{rail}.json', f'tables/same-curves-{rail}.json')
# Held-out check.
for name in ('contract.json', 'check-report.json', 'run-started.json', 'ngspice.json'):
    copy(f'{T8}/held-out-1/{name}', f'held-out/{name}')
for name in ('held-out-1-simulate.log',):
    copy(f'{T8}/{name}', f'held-out/{name}')
for job in sorted(os.listdir(f'{T8}/held-out-1/jobs')):
    for name in ('deck.cir', 'status.json'):
        copy(f'{T8}/held-out-1/jobs/{job}/{name}', f'held-out/decks/{job}/{name}')
# Block: frozen files, edges, run.
B = f'{T8}/block-3'
for name in ('contract.json', 'block.json', 'grid.sp', 'grid-vss.sp', 'nodes.json', 'nodes-vss.json'):
    copy(f'{B}/{name}', f'block/frozen/{name}')
copy(f'{T8}/ngspice-block.json', 'block/frozen/ngspice.json')
copy(f'{T8}/block-3.prepare.log', 'block/frozen/prepare.log')
for edge in ('edge-0253-rise', 'edge-0245-rise', 'edge-0230-fall'):
    for name in ('droop-events.json', 'droop-events-vss.json', 'expected-outputs.json', 'droop-solve.log',
                 'droop-vss-solve.log', 'L0/deck.cir', 'L0/run.log', 'L1/deck.cir', 'L1/run.log'):
        copy(f'{B}/{edge}/{name}', f'block/edges/{edge}/{name}')
for name in ('run-started.json', 'run.json', 'check-report.json'):
    copy(f'{B}/{name}', f'block/run/{name}')
copy(f'{T8}/block-3-run.log', 'block/run/driver-output.txt')
# Calibration (diagnostic, before the freeze).
copy(f'{T8}/block-1/edge-0261-rise/comparison.json', 'calibration/1-estimate-5-events/comparison.json')
copy(f'{T8}/block-2/edge-0261-rise/comparison.json', 'calibration/2-charge-rule/comparison.json')
copy(f'{T8}/calibration-3/comparison-edge-0261-rise.json', 'calibration/3-hot-spot-tables/comparison.json')
for level in ('L0', 'L1'):
    copy(f'{T8}/block-1/edge-0261-rise/{level}/run.log', f'calibration/edge-0261-rise-{level}-run.log')
copy(f'{ROUGH}/rows.json', 'calibration/rough-ground-rule-vs-step7-tables.json')
copy(f'{ROUGH}/rows-hotspot.json', 'calibration/rough-ground-rule-vs-step8-tables.json')
# Scripts, local paths replaced.
TOOLS = [(f'{T8}/block-solve.sh', 'block-solve.sh'), (f'{T8}/block-1-calibration-run.sh', 'block-1-calibration-run.sh'),
         (f'{T8}/held-out-1-run.sh', 'held-out-1-run.sh'), (f'{T8}/block-3-run.sh', 'block-3-run.sh'),
         (f'{ROUGH}/check.py', 'rough-ground-rule-check.py'), (os.path.abspath(__file__), 'assemble.py')]
for src, name in TOOLS:
    text = open(src).read().replace(os.path.dirname(I), '<cell-current-inputs checkout>')
    text = text.replace(ROUGH, '<scratch>').replace('<tmp>', '<tmp>').replace('<home>', '<home>')
    d = os.path.join(OUT, 'tools', name)
    os.makedirs(os.path.dirname(d), exist_ok=True)
    with open(d, 'x') as f:
        f.write(text)
# Large files kept outside git.
outside = {}
for rel in ['block-3/grid-cut.sp', 'block-3/grid-vss-cut.sp', 'events-8/events.json', 'events-8/events-vss.json',
            'events-8/events-summary.json', 'events-8/events-vss-summary.json', 'tables-vdd/tables.bin',
            'tables-vss/tables.bin', 'build-1-vdd/tables/tables.bin', 'build-1-vss/tables/tables.bin']:
    p = f'{T8}/{rel}'
    outside[rel] = {'bytes': os.path.getsize(p), 'sha256': sha(p)}
for edge in ('edge-0253-rise', 'edge-0245-rise', 'edge-0230-fall'):
    for rel in (f'{edge}/L0/trace.raw', f'{edge}/L1/trace.raw', f'{edge}/droop.json', f'{edge}/droop-vss.json'):
        p = f'{B}/{rel}'
        outside[f'block-3/{rel}'] = {'bytes': os.path.getsize(p), 'sha256': sha(p)}
for rel in ('edge-0261-rise/L0/trace.raw', 'edge-0261-rise/L1/trace.raw'):
    p = f'{T8}/block-1/{rel}'
    outside[f'block-1/{rel}'] = {'bytes': os.path.getsize(p), 'sha256': sha(p)}
for job in sorted(os.listdir(f'{T8}/held-out-1/jobs')):
    p = f'{T8}/held-out-1/jobs/{job}/trace.raw'
    outside[f'held-out-1/jobs/{job}/trace.raw'] = {'bytes': os.path.getsize(p), 'sha256': sha(p)}
solver = f'{I}/cpu-droop-step6-20261112/cpu_droop-step6'
outside['solver binary (target/cpu-droop-step6-20261112/cpu_droop-step6)'] = {'bytes': os.path.getsize(solver), 'sha256': sha(solver)}
with open(os.path.join(OUT, 'outside-git.json'), 'x') as f:
    json.dump({'note': 'Files kept in target/cpu-droop-step8-20261125 of the cell-current-inputs checkout '
                       '(block-3 is the frozen block, block-1 the calibration traces, held-out-1 the frozen held-out check).',
               'files': outside}, f, indent=1)
digests = {}
for root, _, names in sorted(os.walk(OUT)):
    for name in sorted(names):
        p = os.path.join(root, name)
        digests[os.path.relpath(p, OUT)] = sha(p)
with open(os.path.join(OUT, 'sha256.json'), 'x') as f:
    json.dump(digests, f, indent=1)
print(len(digests), 'files;', sum(os.path.getsize(os.path.join(r, n)) for r, _, ns in os.walk(OUT) for n in ns) / 1e6, 'MB')
