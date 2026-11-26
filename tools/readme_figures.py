#!/usr/bin/env python3
"""Draw the README's animated figures from estimate 6's clock edge 237.

Edge 237 holds the chip's highest traced squeeze (place2595, 15.65 mV), so the
figures replay it with the run's own numbers:

  python3 -B tools/readme_figures.py extract EVENTS_VSS_JSON TABLES_VSS_DIR
      sums the edge's ground currents from the run's event file and table set
      (both kept outside git) into docs/images/readme/edge-237.json, after
      checking that their charge matches the solver's.
  python3 -B tools/readme_figures.py
      redraws docs/images/readme/*.svg, light and dark, from that file and the
      estimate's viewer.html.

The animations are SVG <animate> elements, which GitHub plays in README images.
"""

import base64
import json
import math
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / 'docs' / 'images' / 'readme'
DATA = OUT / 'edge-237.json'
VIEWER = ROOT / 'docs' / 'benchmarks' / 'results' / '2026-11-26-cpu-droop-estimate-6' / 'viewer.html'

EDGE = 'edge-0237-rise'
WORST = 'place2595'
WORST_NODE = 'ITermNode_li1_465060_726240'  # place2595's ground pin
SOLVER_CHARGE_C = 9.984009194166207e-11      # the solver's charge for this edge and rail
T0_PS, T1_PS = 600, 2400                     # the replayed part of the 10 ns window
STEP_PS = 5                                  # current curve resolution
FRAME_PS = 25                                # flash and ring resolution
BIN_UM = 20                                  # flash and cell-density squares on the die

THEMES = {
    'light': {
        'surface': '#f6f8fa', 'ink': '#1c2532', 'ink2': '#4f5b6b', 'line': '#c9d1da',
        'die': '#e4e9ef', 'cells': '#a8b4c2', 'dip': '#c8304f', 'bounce': '#12707f',
        'both': '#5b3fa8', 'spark': '#e0743c', 'good': '#1a7f4b',
    },
    'dark': {
        'surface': '#161d27', 'ink': '#e6ebf1', 'ink2': '#a9b5c4', 'line': '#36424f',
        'die': '#1f2833', 'cells': '#4a5869', 'dip': '#f06f8b', 'bounce': '#4fc3d6',
        'both': '#b39cf2', 'spark': '#f29a52', 'good': '#4cc38a',
    },
}
FONT = "-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif"


# ---- Data ------------------------------------------------------------------

def node_xy(node):
    """Grid node names end in the pin's position in nanometres."""
    parts = node.split('_')
    return int(parts[-2]) / 1000, int(parts[-1]) / 1000


def event_current(event, tables, fine_ps):
    """(sample times in ps, currents in A) of one event, at the tables' resolution."""
    import numpy as np
    from cell_char import table

    start = event[1] * 1e12
    if event[2] == 'c':
        entry = tables['classes'][event[3]]
        curve = table.blend(entry['curves'], entry['slews_s'], entry['loads_f'], event[4], event[5])
        if curve is None:
            raise SystemExit(f'event outside its table: {event[:6]}')
        return start + tables['start_s'] * 1e12 + np.arange(len(curve)) * fine_ps, np.asarray(curve)
    if event[2] == 't':
        charge, width = event[3], event[4] * 1e12
        times = start + np.arange(max(1, math.ceil(width / fine_ps))) * fine_ps
        middle = times - start + fine_ps / 2
        peak = 2 * charge / (width * 1e-12)
        shape = np.clip(np.where(middle < width / 2, middle, width - middle) / (width / 2), 0, None)
        return times, peak * shape
    raise SystemExit(f'unexpected event kind on the ground rail: {event[:6]}')


def extract(events_path, tables_dir):
    import numpy as np
    sys.path.insert(0, str(ROOT / 'tools'))
    from cell_char import table

    with open(events_path) as handle:
        events = json.load(handle)
    window = next(w for w in events['windows'] if w['name'] == EDGE)
    tables = table.read(tables_dir)
    fine = tables['step_s'] * 1e12
    total = np.zeros(events['window_ps'] // STEP_PS)
    local = np.zeros_like(total)
    flashes = {}
    near = []
    flops = 0
    wx, wy = node_xy(WORST_NODE)
    for event in window['events']:
        times, current = event_current(event, tables, fine)
        slot = (times // STEP_PS).astype(int)
        inside = (slot >= 0) & (slot < len(total))
        np.add.at(total, slot[inside], current[inside] * fine / STEP_PS)
        x, y = node_xy(event[0])
        if math.hypot(x - wx, y - wy) < 5.5:  # place2595 and its two buf_4 neighbours
            np.add.at(local, slot[inside], current[inside] * fine / STEP_PS)
            near.append([event[6], round(event[1] * 1e12)])
        start = event[1] * 1e12
        if 'df' in event[6] and start < 1400:  # flip-flops clocked in the burst after the edge
            flops += 1
        if T0_PS <= start < T1_PS:
            key = (int(x // BIN_UM), int(y // BIN_UM), int((start - T0_PS) // FRAME_PS))
            flashes[key] = flashes.get(key, 0) + 1
    charge = float(total.sum()) * STEP_PS * 1e-12
    if abs(charge / SOLVER_CHARGE_C - 1) > 1e-3:
        raise SystemExit(f'summed charge {charge:.6e} C is not the solver\'s {SOLVER_CHARGE_C:.6e} C')
    first, last = T0_PS // STEP_PS, T1_PS // STEP_PS
    peak = int(np.argmax(total))
    data = {
        'edge': EDGE, 'worst_cell': WORST, 't0_ps': T0_PS, 't1_ps': T1_PS, 'step_ps': STEP_PS,
        'frame_ps': FRAME_PS, 'bin_um': BIN_UM, 'events': len(window['events']),
        'switching_cells': len({event[0] for event in window['events']}),
        'charge_pc': round(charge * 1e12, 3), 'clocked_flip_flops': flops,
        'peak_current_ma': round(float(total[peak]) * 1e3, 1), 'peak_current_ps': peak * STEP_PS,
        'current_ma': [round(float(v) * 1e3, 3) for v in total[first:last]],
        'worst_cell_current_ma': [round(float(v) * 1e3, 3) for v in local[first:last]],
        'worst_cell_events': sorted(near, key=lambda e: e[1]),
        'flashes': sorted([*key, count] for key, count in flashes.items()),
    }
    OUT.mkdir(parents=True, exist_ok=True)
    with open(DATA, 'w') as handle:
        json.dump(data, handle, separators=(',', ':'))
        handle.write('\n')
    print(json.dumps({k: data[k] for k in ('events', 'switching_cells', 'charge_pc', 'clocked_flip_flops', 'peak_current_ma',
                                             'peak_current_ps',
                                             'worst_cell_events')}))


def viewer_data():
    text = VIEWER.read_text()
    start = text.index('{"title"')
    data, _ = json.JSONDecoder().raw_decode(text[start:])
    return data


def squeeze_traces(viewer, edge):
    """{instance: (x, y, [(time_ps, squeeze_mv, dip_mv, bounce_mv), ...])} on one map edge."""
    blob = base64.b64decode(viewer['trace_blob'])
    samples = [int.from_bytes(blob[k:k + 2], 'little', signed=True) for k in range(0, len(blob), 2)]
    edge_index = viewer['map_edges'].index(edge)
    cells = viewer['cells']
    where = {name: (cells['x'][k], cells['y'][k]) for k, name in enumerate(cells['name'])
             if cells['traced'][k] >= 0}
    step = viewer['sample_ps']
    out = {}
    for cell in viewer['traced']:
        for index, first, dip_at, bounce_at, length in cell['traces']:
            if index != edge_index:
                continue
            rows = []
            for k in range(length):
                dip, bounce = samples[dip_at + k] / 1000, samples[bounce_at + k] / 1000
                rows.append(((first + k) * step, dip + bounce, dip, bounce))
            out[cell['instance']] = (*where[cell['instance']], rows)
    return out


def value_at(rows, time_ps, column=1):
    """A trace's value at a time; zero outside its stored span (where it is quiet)."""
    if not rows or time_ps < rows[0][0] or time_ps > rows[-1][0]:
        return 0.0
    step = rows[1][0] - rows[0][0] if len(rows) > 1 else 1
    k = min(int((time_ps - rows[0][0]) // step), len(rows) - 1)
    return rows[k][column]


# ---- Drawing helpers ---------------------------------------------------------

def num(v):
    text = f'{v:.1f}'
    return text[:-2] if text.endswith('.0') else text


def keys(values):
    return ';'.join(f'{v:.4f}'.rstrip('0').rstrip('.') if isinstance(v, float) else str(v) for v in values)


class Canvas:
    def __init__(self, width, height, theme):
        self.t = THEMES[theme]
        self.width, self.height = width, height
        self.defs, self.parts = [], []

    def raw(self, text):
        self.parts.append(text)

    def text(self, x, y, body, size=13, color='ink', weight=400, anchor='start', extra=''):
        self.raw(f'<text x="{num(x)}" y="{num(y)}" font-size="{size}" font-weight="{weight}" '
                 f'fill="{self.t[color]}" text-anchor="{anchor}"{extra}>{body}</text>')

    def line(self, x1, y1, x2, y2, color='line', width=1.0, dash=None, extra=''):
        dashed = f' stroke-dasharray="{dash}"' if dash else ''
        self.raw(f'<line x1="{num(x1)}" y1="{num(y1)}" x2="{num(x2)}" y2="{num(y2)}" stroke="{self.t[color]}" '
                 f'stroke-width="{width}" stroke-linecap="round"{dashed}{extra}/>')

    def svg(self, title, description):
        defs = f'<defs>{"".join(self.defs)}</defs>' if self.defs else ''
        return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.width}" height="{self.height}" '
                f'viewBox="0 0 {self.width} {self.height}" font-family="{FONT}" role="img">'
                f'<title>{title}</title><desc>{description}</desc>{defs}'
                f'<rect width="100%" height="100%" rx="14" fill="{self.t["surface"]}"/>'
                + ''.join(self.parts) + '</svg>\n')


def animate(attribute, dur, key_times, values, discrete=False):
    mode = ' calcMode="discrete"' if discrete else ''
    return (f'<animate attributeName="{attribute}" dur="{dur}s" repeatCount="indefinite"{mode} '
            f'keyTimes="{keys(key_times)}" values="{keys(values)}"/>')


def shown(dur, start, end):
    """A discrete opacity animation: visible from key time start to end (0 <= start < end <= 1)."""
    times, values = [0.0], [1 if start == 0 else 0]
    if start > 0:
        times.append(start)
        values.append(1)
    if end < 1:
        times.append(end)
        values.append(0)
    return animate('opacity', dur, times, values, discrete=True)


def squares_path(bins, left, top, rows, pitch):
    """One path of pitch-sized squares on the die grid, adjacent bins in a row merged."""
    parts = []
    by_row = {}
    for ix, iy in bins:
        by_row.setdefault(iy, []).append(ix)
    for iy, columns in sorted(by_row.items()):
        columns.sort()
        run = [columns[0]]
        for ix in columns[1:] + [None]:
            if ix is not None and ix == run[-1] + 1:
                run.append(ix)
                continue
            width = pitch * len(run) - 1
            parts.append(f'M{left + run[0] * pitch} {top + (rows - 1 - iy) * pitch}h{width}v{pitch - 1}h-{width}z')
            run = [ix]
    return ''.join(parts)


def sparse(times, values):
    """Drop key frames that repeat both neighbours' value."""
    keep = [0] + [i for i in range(1, len(values) - 1)
                  if not (values[i] == values[i - 1] == values[i + 1])] + [len(values) - 1]
    return [times[i] for i in keep], [values[i] for i in keep]


# ---- Figure 1: edge 237 replayed ----------------------------------------------

HERO_DUR = 13.0
RING_MV = 5.0  # traced cells whose squeeze on the edge reaches this get a ring
SWEEP = (0.06, 0.84)  # key times where the replay starts and ends; it holds after


def hero(theme, data, viewer, traces):
    c = Canvas(960, 560, theme)
    t = c.t
    t0, t1 = data['t0_ps'], data['t1_ps']

    def k(time_ps):
        return SWEEP[0] + (time_ps - t0) / (t1 - t0) * (SWEEP[1] - SWEEP[0])

    c.text(28, 42, 'One clock edge, replayed', size=20, weight=700)
    c.text(28, 66, f'Edge 237 of 444 on the 8-bit CPU: {data["switching_cells"]:,} cells switch '
                   f'{data["events"]:,} times. Flashes are switches; rings grow with a cell\'s squeeze.',
           size=13, color='ink2')

    # The die, with its cells as a faint texture (y grows upward on the chip).
    bin_um, pitch = data['bin_um'], 8
    left, top = 28, 96
    die_w, die_h = viewer['die_um'][2], viewer['die_um'][3]
    columns, die_rows = math.ceil(die_w / bin_um), math.ceil(die_h / bin_um)
    s = pitch / bin_um

    def at(x_um, y_um):
        return left + x_um * s, top + (die_rows * bin_um - y_um) * s

    c.raw(f'<rect x="{left - 4}" y="{top - 4}" width="{columns * pitch + 7}" height="{die_rows * pitch + 7}" rx="8" '
          f'fill="{t["die"]}"/>')
    density = {}
    for x, y in zip(viewer['cells']['x'], viewer['cells']['y']):
        key = (int(x // bin_um), int(y // bin_um))
        density[key] = density.get(key, 0) + 1
    ranked = sorted(density.values())
    cuts = [ranked[len(ranked) // 3], ranked[2 * len(ranked) // 3]]
    for level, opacity in enumerate((0.35, 0.6, 0.9)):
        bins = [key for key, n in density.items()
                if (level == 0 and n < cuts[0]) or (level == 1 and cuts[0] <= n < cuts[1])
                or (level == 2 and n >= cuts[1])]
        c.raw(f'<path d="{squares_path(bins, left, top, die_rows, pitch)}" fill="{t["cells"]}" opacity="{opacity}"/>')

    # Flashes: every bin with a switch in a frame lights up then fades.
    frames = {}
    for ix, iy, frame, count in data['flashes']:
        frames.setdefault((frame, 1 if count >= 3 else 0), []).append((ix, iy))
    for (frame, strong), bins in sorted(frames.items()):
        on = k(t0 + frame * data['frame_ps'])
        off = min(k(t0 + frame * data['frame_ps'] + 150), 0.995)
        c.raw(f'<path d="{squares_path(bins, left, top, die_rows, pitch)}" fill="{t["spark"]}" opacity="0">'
              + animate('opacity', HERO_DUR, [0, on - 0.001, on, off, 1],
                        [0, 0, 1 if strong else 0.65, 0, 0]) + '</path>')

    # Rings: each traced cell's squeeze over the replay, biggest drawn first.
    frame_times = list(range(t0, t1 + 1, data['frame_ps']))
    ring_cells = sorted(((max(r[1] for r in rows), name, x, y, rows)
                         for name, (x, y, rows) in traces.items() if rows and max(r[1] for r in rows) >= RING_MV),
                        reverse=True)
    for peak, name, x, y, rows in ring_cells:
        cx, cy = at(x, y)
        radii = [round(1.5 + 3.2 * math.sqrt(max(value_at(rows, f), 0)), 1) for f in frame_times]
        times, radii = sparse([0.0] + [k(f) for f in frame_times] + [1.0], [radii[0]] + radii + [radii[-1]])
        width = 2.2 if name == WORST else 1.2
        c.raw(f'<circle cx="{num(cx)}" cy="{num(cy)}" r="{num(radii[0])}" fill="{t["both"]}" fill-opacity="0.18" '
              f'stroke="{t["both"]}" stroke-width="{width}">'
              + animate('r', HERO_DUR, times, radii) + '</circle>')
    wx, wy = at(traces[WORST][0], traces[WORST][1])
    c.line(wx + 12, wy + 10, wx + 62, wy + 46, color='ink2', width=1)
    c.text(wx + 66, wy + 50, WORST, size=12, weight=700)
    c.text(wx + 66, wy + 65, 'a buf_12 driving 400 fF', size=11, color='ink2')

    # Clock readout in the die's corner, one label per 50 ps.
    for f in range(t0, t1, 50):
        start = 0.0 if f == t0 else k(f)
        end = k(min(f + 50, t1))
        c.raw(f'<g opacity="{1 if f == t0 else 0}">' + shown(HERO_DUR, start, end))
        c.text(left + 14, top + 26, f'{f / 1000:.2f} ns', size=16, weight=700)
        c.text(left + 14, top + 43, 'after the clock edge', size=11, color='ink2')
        c.raw('</g>')
    c.raw(f'<g opacity="0">{shown(HERO_DUR, SWEEP[1], 1.0)}')
    c.text(left + 14, top + 26, f'{t1 / 1000:.2f} ns', size=16, weight=700)
    c.text(left + 14, top + 43, 'after the clock edge', size=11, color='ink2')
    c.raw('</g>')

    # Plots on the right share one time axis.
    px0, px1 = 548, 932
    def px(time_ps):
        return px0 + (time_ps - t0) / (t1 - t0) * (px1 - px0)

    c.defs.append(f'<clipPath id="reveal"><rect x="{px0 - 2}" y="0" width="0" height="560">'
                  + animate('width', HERO_DUR, [0, SWEEP[0], SWEEP[1], 1], [0, 0, px1 - px0 + 4, px1 - px0 + 4])
                  + '</rect></clipPath>')

    def plot(top_y, height, top_value, ticks, title):
        c.text(px0 - 36, top_y - 14, title, size=13, weight=700)
        for v in ticks:
            y = top_y + height - v / top_value * height
            c.line(px0, y, px1, y, color='line', width=0.8, dash=None if v == 0 else '2 4')
            c.text(px0 - 8, y + 4, f'{v}', size=11, color='ink2', anchor='end')

        def y_of(value):
            return top_y + height - value / top_value * height
        return y_of

    cur = data['current_ma']
    step = data['step_ps']
    top_ma = 300
    ya = plot(116, 140, top_ma, (0, 100, 200, 300), 'Current into the ground wire, whole chip (mA)')
    line_a = ' '.join(f'{num(px(t0 + i * step))},{num(ya(min(v, top_ma)))}' for i, v in enumerate(cur))
    area_a = f'M{num(px0)},{num(ya(0))} L{line_a} L{num(px1)},{num(ya(0))}Z'
    c.defs.append(f'<path id="current" d="{area_a}"/>')
    c.raw(f'<use href="#current" fill="{t["spark"]}" opacity="0.12"/>')
    c.raw(f'<g clip-path="url(#reveal)"><use href="#current" fill="{t["spark"]}" fill-opacity="0.35" '
          f'stroke="{t["spark"]}" stroke-width="1.6" stroke-linejoin="round"/></g>')
    burst = data['peak_current_ps']
    c.raw(f'<g opacity="0">{shown(HERO_DUR, k(burst), 1.0)}')
    c.text(px(burst) + 12, ya(data['peak_current_ma']) + 12, f'{num(data["peak_current_ma"])} mA:',
           size=12, weight=700)
    c.text(px(burst) + 12, ya(data['peak_current_ma']) + 27,
           f'the clock reaches {data["clocked_flip_flops"]:,}', size=12, color='ink2')
    c.text(px(burst) + 12, ya(data['peak_current_ma']) + 42, 'flip-flops all over the chip', size=12,
           color='ink2')
    c.raw('</g>')
    switch_times = sorted({e[1] for e in data['worst_cell_events']})
    for when in switch_times:
        c.raw(f'<g opacity="0">{shown(HERO_DUR, k(when), 1.0)}')
        c.line(px(when), ya(0) - 22, px(when), ya(0), color='both', width=2)
        c.raw('</g>')
    c.raw(f'<g opacity="0">{shown(HERO_DUR, k(switch_times[-1]), 1.0)}')
    c.text(px(switch_times[-1]) + 8, ya(0) - 40, f'{WORST} and', size=12, color='both', weight=700)
    c.text(px(switch_times[-1]) + 8, ya(0) - 25, 'two neighbours switch', size=12, color='both', weight=700)
    c.raw('</g>')

    rows = traces[WORST][2]
    top_mv = 20
    yb = plot(318, 150, top_mv, (0, 5, 10, 15, 20), f'Voltage at {WORST}, the most squeezed cell (mV)')
    curves = []
    for column, color, width in ((3, 'bounce', 1.6), (2, 'dip', 1.6), (1, 'both', 2.6)):
        points = [(t0, 0.0)] + [(r[0], r[column]) for r in rows if t0 <= r[0] <= t1] + [(t1, 0.0)]
        curves.append((' '.join(f'{num(px(a))},{num(yb(b))}' for a, b in points), color, width))
    for n, (points, color, width) in enumerate(curves):
        c.defs.append(f'<polyline id="volts{n}" points="{points}" fill="none" stroke-linejoin="round"/>')
        c.raw(f'<use href="#volts{n}" stroke="{t[color]}" stroke-width="{width}" opacity="0.18"/>')
    c.raw('<g clip-path="url(#reveal)">' + ''.join(
        f'<use href="#volts{n}" stroke="{t[color]}" stroke-width="{width}"/>'
        for n, (points, color, width) in enumerate(curves)) + '</g>')
    # The peak as the 1 ps solve gives it (the stored traces are every 5 ps).
    peak = next(cell for cell in viewer['traced'] if cell['instance'] == WORST)['windows'][data['edge']]
    c.raw(f'<g opacity="0">{shown(HERO_DUR, k(peak["time_ps"]), 1.0)}')
    c.raw(f'<circle cx="{num(px(peak["time_ps"]))}" cy="{num(yb(peak["squeeze_mv"]))}" r="4.5" '
          f'fill="{t["both"]}"/>')
    c.text(px1, 326, f'squeeze {peak["squeeze_mv"]:.2f} mV', size=13, weight=700, color='both', anchor='end')
    c.text(px1, 342, f'bounce {peak["bounce_then_mv"]:.2f} + dip {peak["dip_then_mv"]:.2f}', size=12,
           color='ink2', anchor='end')
    c.raw('</g>')
    legend_y = 318 + 150 + 52
    for k_, (label, color) in enumerate((('squeeze (dip + bounce)', 'both'), ('ground bounce', 'bounce'),
                                         ('power dip', 'dip'))):
        x = px0 + [0, 176, 300][k_]
        c.line(x, legend_y - 4, x + 18, legend_y - 4, color=color, width=2.6)
        c.text(x + 24, legend_y, label, size=12, color='ink2')

    for v in range(t0, t1 + 1, 400):
        c.text(px(v), 318 + 150 + 18, f'{v / 1000:.1f}', size=11, color='ink2', anchor='middle')
    c.text(px1, 318 + 150 + 32, 'ns after the clock edge', size=11, color='ink2', anchor='end')

    # The cursor sweeps both plots.
    c.raw(f'<rect x="{px0}" y="104" width="1.5" height="366" fill="{t["ink"]}" opacity="0.55">'
          + animate('x', HERO_DUR, [0, SWEEP[0], SWEEP[1], 1], [px0, px0, px1, px1]) + '</rect>')
    return c.svg('One clock edge replayed',
                 f'Edge 237 of the 8-bit CPU from {t0 / 1000} to {t1 / 1000} ns after the clock edge: '
                 'switches flash across the die, the chip current bursts when the clock reaches the '
                 f'flip-flops, then {WORST} and two neighbours switch and its squeeze peaks at '
                 f'{peak["squeeze_mv"]:.2f} mV.')


# ---- Figure 2: why the voltage droops ----------------------------------------

RAILS_DUR = 7.0


def rails(theme):
    c = Canvas(960, 330, theme)
    t = c.t
    xa, xb, mid = 150, 810, 480
    vdd_y, vss_y, bend = 72, 258, 38
    calm, edge, full, hold, back = 0.0, 0.16, 0.22, 0.58, 0.72

    def rail(y, sign, depth):
        d = y + sign * depth
        return f'M{xa},{y} C{xa + 170},{y} {mid - 120},{d} {mid},{d} C{mid + 120},{d} {xb - 170},{y} {xb},{y}'

    times = [calm, edge, full, hold, back, 1.0]
    depth = [0, 0, bend, bend, 0, 0]
    # Unloaded levels for reference.
    c.line(xa, vdd_y, xb, vdd_y, color='line', width=1, dash='3 5')
    c.line(xa, vss_y, xb, vss_y, color='line', width=1, dash='3 5')
    for y, sign, color in ((vdd_y, 1, 'dip'), (vss_y, -1, 'bounce')):
        c.raw(f'<path d="{rail(y, sign, 0)}" fill="none" stroke="{t[color]}" stroke-width="6" '
              'stroke-linecap="round">'
              + animate('d', RAILS_DUR, times, [rail(y, sign, v) for v in depth]) + '</path>')
    # Supply pads at both ends.
    for x in (xa - 92, xb + 12):
        for y, label, color in ((vdd_y, 'VDD 1.8 V', 'dip'), (vss_y, 'VSS 0 V', 'bounce')):
            c.raw(f'<rect x="{x}" y="{y - 17}" width="80" height="34" rx="7" fill="{t[color]}" opacity="0.16"/>')
            c.text(x + 40, y + 5, label, size=12, weight=700, color=color, anchor='middle')
    # The cell and its supply stubs, which follow the rails.
    box_top, box_bottom = 132, 198  # the rails bend to 110 and 220
    for y_from, y_to, sign in ((vdd_y, box_top, 1), (vss_y, box_bottom, -1)):
        c.raw(f'<line x1="{mid}" y1="{y_from}" x2="{mid}" y2="{y_to}" stroke="{t["ink2"]}" stroke-width="2.5">'
              + animate('y1', RAILS_DUR, times, [y_from + sign * v for v in depth]) + '</line>')
    c.raw(f'<rect x="{mid - 58}" y="{box_top}" width="116" height="{box_bottom - box_top}" rx="10" '
          f'fill="{t["surface"]}" stroke="{t["ink"]}" stroke-width="2"/>')
    c.text(mid, box_top + 29, 'a cell', size=14, weight=700, anchor='middle')
    c.text(mid, box_top + 48, 'switches', size=12, color='ink2', anchor='middle')
    # The clock arrives from the left.
    c.line(mid - 150, 165, mid - 58, 165, color='ink2', width=2)
    c.text(mid - 150, 155, 'clock edge', size=12, color='ink2')
    c.raw(f'<circle cx="{mid - 150}" cy="165" r="5" fill="{t["spark"]}" opacity="0">'
          + animate('cx', RAILS_DUR, [0, edge - 0.06, edge, 1], [mid - 150, mid - 150, mid - 58, mid - 58])
          + animate('opacity', RAILS_DUR, [0, edge - 0.06, edge, edge + 0.02, 1], [0, 1, 1, 0, 0])
          + '</circle>')
    # Current: from both VDD pads into the cell, out into VSS and back to both VSS pads.
    for side in (-1, 1):
        x_pad = xa if side < 0 else xb
        ctrl = x_pad - side * 170
        route = (f'M{x_pad},{vdd_y} C{ctrl},{vdd_y} {mid + side * 120},{vdd_y + bend} '
                 f'{mid},{vdd_y + bend} L{mid},{vss_y - bend} C{mid + side * 120},{vss_y - bend} '
                 f'{ctrl},{vss_y} {x_pad},{vss_y}')
        for n in range(6):
            begin = edge + 0.02 + n * 0.04
            end = begin + 0.2
            c.raw(f'<circle r="4" fill="{t["spark"]}" opacity="0">'
                  f'<animateMotion dur="{RAILS_DUR}s" repeatCount="indefinite" path="{route}" '
                  f'keyPoints="0;0;1;1" keyTimes="0;{begin:.3f};{end:.3f};1" calcMode="linear"/>'
                  + animate('opacity', RAILS_DUR, [0, begin, begin + 0.01, end - 0.01, end, 1], [0, 0, 1, 1, 0, 0])
                  + '</circle>')
    # Labels that appear while the rails are bent.
    arrow_x = mid + 44
    c.raw(f'<g opacity="0">{animate("opacity", RAILS_DUR, [0, full - 0.04, full, hold, back - 0.06, 1], [0, 0, 1, 1, 0, 0])}')
    for y_from, y_to, label, color in ((vdd_y, vdd_y + bend, 'dip', 'dip'), (vss_y, vss_y - bend, 'bounce', 'bounce')):
        c.line(arrow_x, y_from, arrow_x, y_to, color=color, width=2)
        c.line(arrow_x - 5, y_to - (5 if y_to > y_from else -5), arrow_x, y_to, color=color, width=2)
        c.line(arrow_x + 5, y_to - (5 if y_to > y_from else -5), arrow_x, y_to, color=color, width=2)
        c.text(arrow_x + 10, (y_from + y_to) / 2 + 5, label, size=13, weight=700, color=color)
    c.text(mid + 150, 160, 'squeeze = dip + bounce', size=15, weight=700, color='both')
    c.text(mid + 150, 180, 'the cell gets 1.8 V minus the squeeze,', size=12, color='ink2')
    c.text(mid + 150, 196, 'so it switches later', size=12, color='ink2')
    c.raw('</g>')
    c.text(28, 312, 'The wires have resistance, so the current costs voltage along the way. Bends exaggerated: '
                    'on the CPU the worst squeeze is 15.65 mV, under 1% of 1.8 V.', size=12, color='ink2')
    return c.svg('Why the voltage droops',
                 'A cell between a power wire and a ground wire. When the clock edge makes it switch, '
                 'current flows from the power wire through the cell into the ground wire; the power wire '
                 'dips, the ground wire bounces up, and the cell is squeezed by the sum.')


# ---- Figure 3: the steps -------------------------------------------------------

FLOW_DUR = 10.0


def flow(theme):
    c = Canvas(960, 236, theme)
    t = c.t
    steps = [
        ('Wires', 'two grids of 255,000', 'points, from the layout'),
        ('Switching', 'who switches, and when,', 'on each of 444 edges'),
        ('Currents', 'a current pulse', 'for every switch'),
        ('Solve', '10,000 steps of 1 ps', 'per edge and wire'),
        ('Worst spots', 'dip, bounce and squeeze', 'for every cell'),
    ]
    width, gap, top, height = 164, 22, 22, 192
    for n, (title, line1, line2) in enumerate(steps):
        x = 24 + n * (width + gap)
        on, off = 0.04 + n * 0.17, 0.04 + n * 0.17 + 0.2
        c.raw(f'<rect x="{x}" y="{top}" width="{width}" height="{height}" rx="12" fill="{t["die"]}" '
              f'stroke="{t["line"]}" stroke-width="1.5">'
              + animate('stroke', FLOW_DUR, [0, on, on + 0.02, off, off + 0.02, 1],
                        [t['line'], t['line'], t['both'], t['both'], t['line'], t['line']])
              + '</rect>')
        c.raw(f'<circle cx="{x + 22}" cy="{top + 24}" r="12" fill="{t["both"]}"/>')
        c.raw(f'<text x="{x + 22}" y="{top + 29}" font-size="13" font-weight="700" fill="{t["surface"]}" '
              f'text-anchor="middle">{n + 1}</text>')
        c.text(x + 42, top + 29, title, size=15, weight=700)
        icon_x, icon_y = x + 22, top + 52
        draw_icon(c, n, icon_x, icon_y, on)
        c.text(x + 16, top + 158, line1, size=12, color='ink2')
        c.text(x + 16, top + 174, line2, size=12, color='ink2')
        if n < len(steps) - 1:
            ax = x + width + 4
            c.raw(f'<path d="M{ax},{top + 90} l12,10 l-12,10" fill="none" stroke="{t["ink2"]}" stroke-width="2" '
                  'stroke-linecap="round" stroke-linejoin="round"/>')
    return c.svg('How Droop works',
                 'Five steps: read the power and ground grids from the layout, find which cells switch on '
                 'each clock edge, give each switch a current pulse, solve the grid over 10,000 time steps, '
                 'and report the worst dip, bounce and squeeze for every cell.')


def draw_icon(c, n, x, y, on):
    """A small drawing for each step, 120 x 80 px from (x, y)."""
    t = c.t
    if n == 0:  # a resistor mesh
        for i in range(5):
            c.line(x + i * 30, y + 4, x + i * 30, y + 76, color='ink2', width=1.2)
        for j in range(4):
            c.line(x, y + 4 + j * 24, x + 120, y + 4 + j * 24, color='ink2', width=1.2)
        for i in range(5):
            for j in range(4):
                c.raw(f'<circle cx="{x + i * 30}" cy="{y + 4 + j * 24}" r="3" fill="{t["dip"]}"/>')
    elif n == 1:  # a clock edge and cells lighting up
        c.raw(f'<path d="M{x},{y + 30} h30 v-24 h40 v24 h40" fill="none" stroke="{t["ink2"]}" stroke-width="2"/>')
        for i in range(6):
            for j in range(2):
                cx, cy = x + 8 + i * 21, y + 50 + j * 20
                lit = (i * 3 + j * 5) % 4 == 0
                delay = on + 0.02 + 0.015 * (i + j)
                anim = animate('opacity', FLOW_DUR, [0, delay, delay + 0.03, 1], [0.25, 0.25, 1, 0.25]) if lit else ''
                c.raw(f'<rect x="{cx - 7}" y="{cy - 7}" width="14" height="14" rx="3" '
                      f'fill="{t["spark"] if lit else t["cells"]}" opacity="{0.25 if lit else 0.5}">{anim}</rect>')
    elif n == 2:  # pulses adding up
        for k, (shift, scale) in enumerate(((0, 0.5), (18, 0.8), (40, 0.35))):
            px = x + shift
            c.raw(f'<path d="M{px},{y + 74} C{px + 10},{y + 74} {px + 14},{y + 74 - 50 * scale} {px + 22},'
                  f'{y + 74 - 56 * scale} C{px + 32},{y + 74 - 50 * scale} {px + 40},{y + 74} {px + 70},{y + 74}" '
                  f'fill="none" stroke="{t["spark"]}" stroke-width="1.6" opacity="0.55"/>')
        c.raw(f'<path d="M{x},{y + 74} C{x + 14},{y + 74} {x + 20},{y + 14} {x + 36},{y + 10} '
              f'C{x + 56},{y + 8} {x + 70},{y + 74} {x + 120},{y + 74}" fill="none" stroke="{t["spark"]}" '
              'stroke-width="2.6"/>')
        c.line(x, y + 76, x + 120, y + 76, color='line', width=1.2)
    elif n == 3:  # one matrix, reused every step
        c.raw(f'<path d="M{x + 6},{y + 4} h-6 v72 h6 M{x + 66},{y + 4} h6 v72 h-6" fill="none" '
              f'stroke="{t["ink2"]}" stroke-width="2"/>')
        for i in range(6):
            for j in range(6):
                if abs(i - j) <= 1 or (i + j) % 5 == 0:
                    c.raw(f'<rect x="{x + 6 + j * 10}" y="{y + 8 + i * 11}" width="7" height="7" rx="1.5" '
                          f'fill="{t["bounce"] if i == j else t["cells"]}"/>')
        c.raw(f'<path d="M{x + 104},{y + 20} a18,18 0 1,1 -2,0" fill="none" stroke="{t["both"]}" stroke-width="2"/>')
        c.text(x + 103, y + 48, '×10k', size=11, weight=700, color='both', anchor='middle')
    else:  # a heat map
        ramp = ['cells', 'spark', 'dip', 'both']
        for i in range(6):
            for j in range(4):
                v = max(0, 3 - abs(i - 4) - abs(j - 1))
                c.raw(f'<rect x="{x + i * 20}" y="{y + 2 + j * 19}" width="18" height="17" rx="2.5" '
                      f'fill="{t[ramp[min(v, 3)]]}" opacity="{0.45 + 0.18 * v:.2f}"/>')


# ---- Figure 4: the checks ------------------------------------------------------

CHECKS_DUR = 9.0


def checks(theme):
    c = Canvas(960, 340, theme)
    t = c.t
    c.text(28, 40, 'Each layer was checked before the next was built on it', size=15, weight=700)
    ladder = [
        ('Grid solver', 'matches ngspice and PDNSim on 3 test networks'),
        ('Five-cell current model', '336 of 336 held-out points within limits'),
        ('Currents fed into the grid', '42 of 42 grid nodes within limits'),
        ('Tables for the other cells', '202 of 202 held-out points within limits'),
        ('Cells around the worst spots', '57 + 28 cells, transistor by transistor'),
    ]
    for n, (title, note) in enumerate(ladder):
        y = 74 + n * 52
        on = 0.06 + n * 0.07
        c.raw(f'<g opacity="0">{animate("opacity", CHECKS_DUR, [0, on, on + 0.03, 0.93, 0.97, 1], [0, 0, 1, 1, 0, 0])}'
              f'<circle cx="44" cy="{y + 8}" r="12" fill="{t["good"]}"/>'
              f'<path d="M38,{y + 8} l4.5,4.5 l8,-9" fill="none" stroke="{t["surface"]}" stroke-width="2.6" '
              'stroke-linecap="round" stroke-linejoin="round"/></g>')
        if n < len(ladder) - 1:
            c.line(44, y + 24, 44, y + 44, color='line', width=2)
        c.text(68, y + 6, title, size=14, weight=700)
        c.text(68, y + 23, note, size=12, color='ink2')

    c.text(500, 40, 'At the worst spots: ngspice against Droop', size=15, weight=700)
    x0, scale = 560, 17.5  # px per mV
    rows = [('Power dip', 6.79, 6.85, 'dip'), ('Ground bounce', 16.22, 15.40, 'bounce'),
            ('Squeeze', 16.40, 15.65, 'both')]
    grow0, grow1 = 0.36, 0.52
    for n, (label, ref, ours, color) in enumerate(rows):
        y = 66 + n * 74
        c.text(500, y + 4, label, size=13, weight=700)
        lo, hi = x0 + ref * 0.9 * scale, x0 + ref * 1.1 * scale
        c.raw(f'<rect x="{num(lo)}" y="{y + 10}" width="{num(hi - lo)}" height="46" rx="4" fill="{t["good"]}" '
              f'opacity="0.14"/>')
        for k, (value, fill, opacity, name) in enumerate(((ref, 'ink2', 0.55, 'ngspice'), (ours, color, 1, 'Droop'))):
            by = y + 14 + k * 20
            start, end = grow0 + k * 0.05 + n * 0.05, grow1 + k * 0.05 + n * 0.05
            full = value * scale
            c.text(500, by + 12, name, size=11, color='ink2')
            c.raw(f'<rect x="{x0}" y="{by}" width="0" height="16" rx="4" fill="{t[fill]}" opacity="{opacity}">'
                  + animate('width', CHECKS_DUR, [0, start, end, 0.93, 0.97, 1],
                            [0, 0, round(full, 1), round(full, 1), 0, 0])
                  + '</rect>')
            c.raw(f'<g opacity="0">'
                  f'{animate("opacity", CHECKS_DUR, [0, end, end + 0.02, 0.93, 0.97, 1], [0, 0, 1, 1, 0, 0])}')
            c.text(max(x0 + full, hi) + 8, by + 12, f'{value:.2f} mV', size=12, weight=700 if k else 400,
                   color=color if k else 'ink2')
            c.raw('</g>')
    axis_y = 66 + 3 * 74 - 2
    for v in (0, 5, 10, 15):
        c.line(x0 + v * scale, axis_y, x0 + v * scale, axis_y + 5, color='line', width=1.2)
        c.text(x0 + v * scale, axis_y + 19, f'{v} mV', size=11, color='ink2', anchor='middle')
    c.raw(f'<rect x="{x0}" y="{axis_y + 33}" width="16" height="10" rx="2" fill="{t["good"]}" opacity="0.3"/>')
    c.text(x0 + 22, axis_y + 42, 'frozen limit: within 10% of ngspice, set before the run', size=12, color='ink2')
    return c.svg('Checks',
                 'Left: five layers of checks, all passed. Right: at the worst spots ngspice gives a 6.79 mV '
                 'dip, a 16.22 mV bounce and a 16.40 mV squeeze; Droop gives 6.85, 15.40 and 15.65 mV, '
                 'each inside the frozen 10% limit.')


def draw():
    with open(DATA) as handle:
        data = json.load(handle)
    viewer = viewer_data()
    traces = squeeze_traces(viewer, data['edge'])
    for theme in THEMES:
        for name, svg in (('edge-237', hero(theme, data, viewer, traces)), ('droop', rails(theme)),
                          ('flow', flow(theme)), ('checks', checks(theme))):
            path = OUT / f'{name}-{theme}.svg'
            path.write_text(svg)
            print(f'{path.relative_to(ROOT)}: {len(svg) / 1024:.0f} KB')


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == 'extract':
        extract(sys.argv[2], sys.argv[3])
    elif len(sys.argv) == 1:
        draw()
    else:
        raise SystemExit(__doc__)
