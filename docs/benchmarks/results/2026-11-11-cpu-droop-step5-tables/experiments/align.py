"""Experiment: grid-density check with finer bins and t50-aligned blending."""
import json, os, sys
import numpy as np
sys.path.insert(0, sys.argv[1])
from cell_char import run, signal, table

T5 = sys.argv[2]
classes = [int(x) for x in sys.argv[3].split(',')]
BIN = float(sys.argv[4])
plan = json.load(open(f'{T5}/calibration/plan.json'))
edges = signal.START_S + BIN * np.arange(int(round((signal.END_S - signal.START_S) / BIN)) + 1)

def t50(means):
    base = means[:int(1e-9 / BIN)].mean(), means[-int(1e-9 / BIN):].mean()
    b = np.where(edges[:-1] < 0, base[0], base[1])
    c = np.cumsum(np.abs(means - b))
    return float(np.interp(0.5 * c[-1], c, edges[1:]))

def shift(means, delta):
    q = np.concatenate([[0.0], np.cumsum(means) * BIN])
    def Q(t):
        k = np.clip(np.floor((t - edges[0]) / BIN).astype(int), 0, len(means) - 1)
        return q[k] + (t - edges[k]) * means[k]
    return np.diff(Q(edges - delta)) / BIN

for c in classes:
    entry = plan['classes'][c]
    S, L = entry['slews_s'], entry['loads_f']
    curves = [[None] * len(L) for _ in S]; natives = {}
    for job in plan['jobs']:
        if job['class'] == c and job['level'] == 0:
            tr, _ = run.native(f'{T5}/calibration/jobs/{job["name"]}')
            natives[(job['slew_index'], job['load_index'])] = tr
            curves[job['slew_index']][job['load_index']] = signal.bins(tr, step=BIN)
    times = [[t50(curves[i][j]) for j in range(len(L))] for i in range(len(S))]
    worst_plain, worst_aligned, worst_store = 0, 0, 0
    for (i, j), around in table.left_out(S, L):
        (a, b), (cc, d) = around
        si = [a, b] if a != b else [i]; lj = [cc, d] if cc != d else [j]
        ws = [((S[i] - S[a]) / (S[b] - S[a])) if a != b else 0.0]
        wl = [((L[j] - L[cc]) / (L[d] - L[cc])) if cc != d else 0.0]
        corners = []
        for x, wx in zip((si[0], si[-1]), (1 - ws[0], ws[0])):
            for y, wy in zip((lj[0], lj[-1]), (1 - wl[0], wl[0])):
                corners.append((wx * wy, x, y))
        plain = sum(w * curves[x][y] for w, x, y in corners)
        target = sum(w * times[x][y] for w, x, y in corners)
        aligned = sum(w * shift(curves[x][y], target - times[x][y]) for w, x, y in corners)
        ref = natives[(i, j)]
        rp = signal.compare(signal.step_signal(plain, step=BIN), ref)
        ra = signal.compare(signal.step_signal(aligned, step=BIN), ref)
        rs = signal.compare(signal.step_signal(curves[i][j], step=BIN), ref)
        worst_plain = max(worst_plain, rp['worst_ratio']); worst_aligned = max(worst_aligned, ra['worst_ratio'])
        worst_store = max(worst_store, rs['worst_ratio'])
        if ra['worst_ratio'] > 1: print('   aligned fail', c, (i, j), ra['worst'], round(ra['worst_ratio'], 2))
    print(c, 'plain %.2f aligned %.2f storage %.3f' % (worst_plain, worst_aligned, worst_store), flush=True)
