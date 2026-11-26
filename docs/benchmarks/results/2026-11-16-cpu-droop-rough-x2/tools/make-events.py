"""Make the rough-x2 events file (run inline on November 16, 2026; kept here as run).

Usage: python3 -I -B make-events.py ESTIMATE_4_EVENTS_JSON OUT_JSON WINDOW,WINDOW,...
Keeps the named windows and doubles every rough triangle's charge (event[3]); the width
(event[4]) is unchanged, so the triangle's peak current doubles too.
"""
import json, sys
src, dst, names = sys.argv[1], sys.argv[2], set(sys.argv[3].split(','))
ev = json.load(open(src))
ev['windows'] = [w for w in ev['windows'] if w['name'] in names]
n = 0
for w in ev['windows']:
    for e in w['events']:
        if e[2] == 't':
            e[3] *= 2.0; n += 1
ev['note'] = 'Diagnostic: estimate 4 events for the 12 map windows with every rough triangle charge doubled (same width, so twice the peak current).'
with open(dst, 'x') as h:
    json.dump(ev, h)
print(len(ev['windows']), 'windows,', n, 'rough events doubled')
