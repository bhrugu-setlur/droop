"""Supply-current signals, their exact integrals, and the accepted model's error measures.

A signal is (t, v): numpy arrays with nondecreasing times, linear between
samples. Two samples at the same time are a jump, so a step function (a curve
stored as per-step means) is a signal too. Times are seconds from the changed
input's 50% crossing; currents are amperes drawn from the supply.

The measures and limits are those of the accepted model's contract
(docs/development/acceptance-contract/combined-proposal.md), on the window
[START_S, END_S]. B(t) is the initial quiescent current before 0 and the final
one from 0 on; quiescent currents are means over the first and last
nanosecond of the window. `compare` returns each error divided by its
allowance, so 1.0 is the limit.
"""

import numpy as np

START_S, END_S = -2e-9, 10e-9
# Curves are stored as mean currents over 0.25 ps steps (the simulations' largest
# step); 1 ps steps lost up to 0.2 of an allowance on tiny-current classes.
BIN_S = 0.25e-12
QUIESCENT_S = 1e-9
AVERAGE_S = 10e-12           # the peak measure averages current over 10 ps
PEAK_GRID_S = 0.25e-12       # times at which the 10 ps averages are compared
CHARGE_FLOOR_C = 0.1e-15
ACTIVITY_FLOOR_C = 0.02e-15
BASELINE_FACTOR = 10.0
ENERGY_SHARE, INTEGRATED_SHARE, PEAK_SHARE, TIMING_SHARE, QUIESCENT_SHARE = 0.10, 0.20, 0.20, 0.10, 0.10
PEAK_FLOOR_A, TIMING_FLOOR_S, QUIESCENT_FLOOR_A = 10e-6, 20e-12, 1e-9


def _check(signal, start, end):
    t, v = signal
    if t.ndim != 1 or t.shape != v.shape or t.size < 2 or np.any(np.diff(t) < 0):
        raise ValueError('a signal needs matching, sorted time and value arrays')
    if t[0] > start or t[-1] < end:
        raise ValueError(f'signal covers {t[0]:.3e}..{t[-1]:.3e} s, not {start:.3e}..{end:.3e} s')
    if not np.all(np.isfinite(v)):
        raise ValueError('signal has non-finite values')


def value(signal, at, side):
    """Value just after (side 'right') or just before (side 'left') each time in `at`."""
    t, v = signal
    at = np.asarray(at, dtype=float)
    if side == 'right':
        k = np.clip(np.searchsorted(t, at, side='right') - 1, 0, t.size - 2)
    else:
        k = np.clip(np.searchsorted(t, at, side='left') - 1, 0, t.size - 2)
    t0, t1, v0, v1 = t[k], t[k + 1], v[k], v[k + 1]
    span = t1 - t0
    fraction = np.where(span > 0, (at - t0) / np.where(span > 0, span, 1.0), 1.0 if side == 'left' else 0.0)
    return v0 + np.clip(fraction, 0.0, 1.0) * (v1 - v0)


def cumulative(signal, at):
    """Exact integral of the signal from its first sample to each time in `at`."""
    t, v = signal
    done = np.concatenate([[0.0], np.cumsum(np.diff(t) * (v[:-1] + v[1:]) / 2.0)])
    at = np.asarray(at, dtype=float)
    k = np.clip(np.searchsorted(t, at, side='right') - 1, 0, t.size - 2)
    t0, t1, v0, v1 = t[k], t[k + 1], v[k], v[k + 1]
    span = t1 - t0
    inside = np.clip(at - t0, 0.0, None)
    v_at = v0 + np.where(span > 0, inside / np.where(span > 0, span, 1.0), 0.0) * (v1 - v0)
    return done[k] + inside * (v0 + v_at) / 2.0


def integral(signal, start, end):
    edges = cumulative(signal, [start, end])
    return float(edges[1] - edges[0])


def bins(signal, start=START_S, end=END_S, step=BIN_S):
    """Mean current in each step of [start, end]: exact charge per step."""
    count = int(round((end - start) / step))
    edges = start + step * np.arange(count + 1)
    return np.diff(cumulative(signal, edges)) / step


def step_signal(means, start=START_S, step=BIN_S):
    """The step function of per-step means, as a signal with jumps at the step edges."""
    edges = start + step * np.arange(len(means) + 1)
    return np.repeat(edges, 2)[1:-1], np.repeat(np.asarray(means, dtype=float), 2)


def baseline(initial_a, final_a, start=START_S, end=END_S):
    return np.array([start, 0.0, 0.0, end]), np.array([initial_a, initial_a, final_a, final_a])


def quiescent(signal, start=START_S, end=END_S):
    initial = integral(signal, start, start + QUIESCENT_S) / QUIESCENT_S
    final = integral(signal, end - QUIESCENT_S, end) / QUIESCENT_S
    return initial, final


def _segments(a, b, start, end):
    times = np.unique(np.concatenate([a[0], b[0], [0.0, start, end]]))
    times = times[(times >= start) & (times <= end)]
    s, e = times[:-1], times[1:]
    d0 = value(a, s, 'right') - value(b, s, 'right')
    d1 = value(a, e, 'left') - value(b, e, 'left')
    width = e - s
    same = d0 * d1 >= 0
    gap = np.abs(d0 - d1)
    area = np.where(same, np.abs(d0 + d1) / 2.0 * width,
                    (d0 * d0 + d1 * d1) / (2.0 * np.where(gap > 0, gap, 1.0)) * width)
    return e, area


def absolute_difference(a, b, start=START_S, end=END_S):
    """Exact integral of |a - b| over [start, end], zero crossings included."""
    return float(_segments(a, b, start, end)[1].sum())


def activity_times(signal, base, fractions=(0.1, 0.5, 0.9), start=START_S, end=END_S):
    """Times where the accumulated |signal - base| reaches each fraction of its total."""
    ends, area = _segments(signal, base, start, end)
    total_curve = np.concatenate([[0.0], np.cumsum(area)])
    times = np.concatenate([[start], ends])
    total = total_curve[-1]
    if total <= 0:
        return [None for _ in fractions]
    return [float(np.interp(fraction * total, total_curve, times)) for fraction in fractions]


def averaged(signal, start=START_S, end=END_S):
    """10 ps centred averages of the signal on the comparison grid."""
    centres = np.arange(start + AVERAGE_S / 2, end - AVERAGE_S / 2 + PEAK_GRID_S / 2, PEAK_GRID_S)
    half = AVERAGE_S / 2
    return (cumulative(signal, centres + half) - cumulative(signal, centres - half)) / AVERAGE_S


def compare(prediction, reference, start=START_S, end=END_S):
    """Each error of `prediction` against `reference` over its allowance (1.0 = limit)."""
    _check(prediction, start, end)
    _check(reference, start, end)
    p_initial, p_final = quiescent(prediction, start, end)
    r_initial, r_final = quiescent(reference, start, end)
    p_base, r_base = baseline(p_initial, p_final, start, end), baseline(r_initial, r_final, start, end)
    activity = absolute_difference(reference, r_base, start, end)
    normal = max(activity, CHARGE_FLOOR_C)
    p_charge, r_charge = integral(prediction, start, end), integral(reference, start, end)
    p_excess = p_charge - integral(p_base, start, end)
    r_excess = r_charge - integral(r_base, start, end)
    ratios = {
        'total_energy': abs(p_charge - r_charge) / (ENERGY_SHARE * normal),
        'excess_energy': abs(p_excess - r_excess) / (ENERGY_SHARE * normal),
        'integrated_current': absolute_difference(prediction, reference, start, end) / (INTEGRATED_SHARE * normal),
    }
    p_avg, r_avg = averaged(prediction, start, end), averaged(reference, start, end)
    peak = float(np.max(np.abs(r_avg - averaged(r_base, start, end))))
    ratios['averaged_current'] = float(np.max(np.abs(p_avg - r_avg))) / max(PEAK_FLOOR_A, PEAK_SHARE * peak)
    ratios['initial_quiescent'] = abs(p_initial - r_initial) / max(QUIESCENT_SHARE * abs(r_initial), QUIESCENT_FLOOR_A)
    ratios['final_quiescent'] = abs(p_final - r_final) / max(QUIESCENT_SHARE * abs(r_final), QUIESCENT_FLOOR_A)
    # Timing: 'quiescent' references have none; 'unresolved' ones are active but
    # a quiescent-current shift could move their timing (the accepted contract
    # makes such a reference invalid, not a pass or a fail).
    spread = abs(r_final - r_initial) * (end - start)
    timing = None
    if activity <= ACTIVITY_FLOOR_C:
        timing_status = 'quiescent'
    elif activity <= BASELINE_FACTOR * spread:
        timing_status = 'unresolved'
    else:
        timing_status = 'eligible'
        r_times = activity_times(reference, r_base, start=start, end=end)
        p_times = activity_times(prediction, p_base, start=start, end=end)
        allowance = max(TIMING_FLOOR_S, TIMING_SHARE * (r_times[2] - r_times[0]))
        # An active reference with a quiet prediction fails timing (as the accepted code does).
        if None in p_times or absolute_difference(prediction, p_base, start, end) <= ACTIVITY_FLOOR_C:
            ratios['timing'] = float('inf')
        else:
            ratios['timing'] = max(abs(p - r) for p, r in zip(p_times, r_times)) / allowance
        timing = {'reference_s': r_times, 'prediction_s': p_times}
    worst = max(ratios, key=ratios.get)
    return {'ratios': ratios, 'worst': worst, 'worst_ratio': ratios[worst],
            'activity_c': activity, 'charge_c': r_charge, 'averaged_peak_a': peak,
            'timing_status': timing_status, 'timing': timing}
