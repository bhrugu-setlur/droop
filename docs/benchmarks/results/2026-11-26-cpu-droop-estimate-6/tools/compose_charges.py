"""Every estimate-6 VDD event's charge without loading the accepted model.

Estimate 6's VDD events are estimate 5's with the hot-spot `buf_4` rising events inside the new
tables' grid turned from rough triangles into table events, one for one. Every other event must be
identical and keeps estimate 5's charge; a new table event's charge is the blend of its grid
curves' charges with the tables' weights (CurveTables::charge in src/char_tables.rs).

Usage: python3 -B compose_charges.py TOOLS_DIR EVENTS_5 CHARGES_5 EVENTS_6 TABLES_DIR OUT_JSON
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
windows, counts = [], {'same': 0, 'new table': 0}
for a, b in zip(one['windows'], two['windows']):
    if len(a['events']) != len(b['events']) or len(old[a['name']]) != len(a['events']):
        raise SystemExit(f'{a["name"]}: event counts differ')
    charges = []
    for ea, eb, qa in zip(a['events'], b['events'], old[a['name']]):
        if ea == eb:
            charges.append(qa)
            counts['same'] += 1
        elif eb[2] == 'c' and ea[2] == 't' and ea[0] == eb[0] and ea[1] == eb[1] and ea[6] == eb[6] == 'buf_4':
            charges.append(table_charge(eb))
            counts['new table'] += 1
        else:
            raise SystemExit(f'{a["name"]}: unexpected change {ea} -> {eb}')
    windows.append({'name': b['name'], 'charges_c': charges})
with open(out, 'x') as handle:
    json.dump({'format': 'droop-cpu-droop-charges-v1', 'windows': windows,
               'composed': "estimate 5's charges; the new buf_4 table events from the tables"}, handle)
print(counts)
