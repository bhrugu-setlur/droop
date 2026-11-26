"""Make a ground events file for the rough-pulse check (estimate 5, November 17, 2026).

Usage: python3 -I -B make-events.py EVENTS_VSS_JSON OUT_JSON FACTOR WINDOW,WINDOW,...
Keeps the named windows and multiplies every rough ground triangle's charge (event[3]) by
FACTOR; the width (event[4]) is unchanged. Table events are untouched.
"""
import json, sys
src, dst, factor, names = sys.argv[1], sys.argv[2], float(sys.argv[3]), set(sys.argv[4].split(','))
ev = json.load(open(src))
ev['windows'] = [w for w in ev['windows'] if w['name'] in names]
n = 0
for w in ev['windows']:
    for e in w['events']:
        if e[2] == 't':
            e[3] *= factor; n += 1
ev['note'] = f'Diagnostic: estimate 5 ground events for the 12 map windows, rough triangle charge x{factor:g}.'
with open(dst, 'x') as h:
    json.dump(ev, h)
print(len(ev['windows']), 'windows,', n, 'rough events scaled by', factor)
