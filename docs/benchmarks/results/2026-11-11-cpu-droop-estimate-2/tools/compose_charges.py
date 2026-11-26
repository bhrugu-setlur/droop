"""Every estimate-2 event's charge without loading the accepted model.

Estimate 2's events (step4_events with --tables) are estimate 1's events
(events-v3.json) with the rough triangles of the characterized classes
replaced, one for one, by table events. Accepted-model and rough events are
checked to be identical, event by event, and keep estimate 1's charges
(charges-v2.json, from `cpu_droop charges`). A table event's charge is the
blend of its grid curves' charges with the same weights as the tables'
curve (CurveTables::charge in src/char_tables.rs).

Usage: python3 -B compose_charges.py TOOLS_DIR EVENTS_1 CHARGES_1 EVENTS_2 TABLES_DIR OUT_JSON
"""
import json, sys
tools, events_1, charges_1, events_2, tables_dir, out = sys.argv[1:7]
sys.path.insert(0, tools)
from cell_char import table

tables = table.read(tables_dir)
step = tables['step_s']
totals = [[[float(c.sum() * step) for c in row] for row in entry['curves']] for entry in tables['classes']]


def table_charge(event):
    entry = tables['classes'][event[3]]
    s, l = table.locate(entry['slews_s'], event[4]), table.locate(entry['loads_f'], event[5])
    if s is None or l is None:
        raise SystemExit(f'table event outside its grid: {event}')
    (i0, i1, u), (j0, j1, w) = s, l
    t = totals[event[3]]
    return ((1 - u) * (1 - w) * t[i0][j0] + u * (1 - w) * t[i1][j0]
            + (1 - u) * w * t[i0][j1] + u * w * t[i1][j1])


one = json.load(open(events_1))
two = json.load(open(events_2))
old = {w['name']: w['charges_c'] for w in json.load(open(charges_1))['windows']}
if [w['name'] for w in one['windows']] != [w['name'] for w in two['windows']]:
    raise SystemExit('the two event files have different windows')
windows, counts = [], {'same': 0, 'table': 0}
for a, b in zip(one['windows'], two['windows']):
    if len(a['events']) != len(b['events']) or len(old[a['name']]) != len(a['events']):
        raise SystemExit(f'{a["name"]}: event counts differ')
    charges = []
    for ea, eb, qa in zip(a['events'], b['events'], old[a['name']]):
        if eb[2] == 'c':
            if ea[2] != 't' or ea[0] != eb[0] or ea[1] != eb[1] or ea[6] != eb[6]:
                raise SystemExit(f'{a["name"]}: table event {eb} does not replace a rough event ({ea})')
            charges.append(table_charge(eb))
            counts['table'] += 1
        else:
            if ea != eb:
                raise SystemExit(f'{a["name"]}: events differ: {ea} vs {eb}')
            charges.append(qa)
            counts['same'] += 1
    windows.append({'name': b['name'], 'charges_c': charges})
with open(out, 'x') as handle:
    json.dump({'format': 'droop-cpu-droop-charges-v1', 'windows': windows,
               'composed': 'accepted-model and rough events from estimate 1; table events from the tables'}, handle)
print(counts)
