"""Rough supply-current pulses for any cell from its library power tables.

One switching event (an input changes while the other inputs and any stored
bit hold) gets a triangle of current drawn from the supply. Its charge comes
from the library's internal energy tables. It starts at the input's 50%
crossing (time 0) and ends when the output has finished switching: the timing
arc's delay plus its output transition (twice the transition if the arc has no
delay table, twice the input slew when no output changes).

Two readings of the library's energy numbers are supported, because the
Liberty format leaves open how the load's charging energy is split:
- 'half': the library removed half of C*V^2 from every output edge (which is
  why its falling-output energies can be negative); supply energy is
  internal + C*V^2/2 on each output edge.
- 'rise': supply energy is internal on each edge plus C*V^2 on rising edges.
Step 1 measures both against the accepted five-cell model and picks one.
"""

from . import liberty

VDD = 1.8


def _matches(when, state):
    return when is None or liberty.evaluate(when, state)


def output_changes(cell, pin, edge, state, stored):
    """Return {output: 'rise'|'fall'} for an input change; `state` maps input -> bool before."""
    before = dict(state)
    after = dict(state)
    after[pin] = edge == 'rise'
    changes = {}
    if cell.sequential:
        kind, group = cell.sequential[0]
        internal = group.args[0] if group.args else 'IQ'
        internal_n = group.args[1] if len(group.args) > 1 else None
        q_before = bool(stored)
        q_after = q_before
        if kind == 'ff':
            clock = group.attrs.get('clocked_on')
            fired = (not liberty.evaluate(clock, before)) and liberty.evaluate(clock, after)
            clear, preset = group.attrs.get('clear'), group.attrs.get('preset')
            if clear and liberty.evaluate(clear, after):
                q_after = False
            elif preset and liberty.evaluate(preset, after):
                q_after = True
            elif fired:
                q_after = liberty.evaluate(group.attrs['next_state'], {**before, internal: q_before})
        elif kind == 'latch':
            enable = group.attrs.get('enable')
            if enable and liberty.evaluate(enable, after):
                q_after = liberty.evaluate(group.attrs['data_in'], after)
        for name, function in cell.function.items():
            if not function:
                continue
            values_before = {**before, internal: q_before}
            values_after = {**after, internal: q_after}
            if internal_n:
                values_before[internal_n], values_after[internal_n] = not q_before, not q_after
            old, new = liberty.evaluate(function, values_before), liberty.evaluate(function, values_after)
            if old != new:
                changes[name] = 'rise' if new else 'fall'
        return changes
    for name, function in cell.function.items():
        if not function:
            continue
        old, new = liberty.evaluate(function, before), liberty.evaluate(function, after)
        if old != new:
            changes[name] = 'rise' if new else 'fall'
    return changes


def _timing_arc(cell, output, pin, edge, direction, values):
    """The output's timing arc from `pin` for this change: matching `when`, and a
    positive-unate arc when input and output move the same way, negative-unate otherwise."""
    wanted = 'positive_unate' if edge == direction else 'negative_unate'
    arcs = [arc for arc in cell.transition
            if arc['pin'] == output and arc['related'] == pin and _matches(arc['when'], values)]
    for arc in arcs:
        if arc['sense'] in (wanted, None, 'non_unate'):
            return arc
    return arcs[0] if arcs else None


def event_parts(cell, pin, edge, state, stored, slew_ns, load_pf, convention):
    """Return ([(charge in C, width in s), ...], output changes) for one event.

    Each changing output gets its own triangle: its arc energy plus its load
    term, from the input's crossing until the output has finished switching
    (the arc's delay plus its output transition, the arc chosen by timing
    sense). The input pin's own energy
    joins the first output's triangle, or forms a triangle twice the input slew
    wide when no output changes. `load_pf` is one load for every output, or a
    dict of load per output.
    """
    loads = load_pf if isinstance(load_pf, dict) else {name: load_pf for name in cell.outputs}
    changes = output_changes(cell, pin, edge, state, stored)
    values = dict(state)
    if cell.sequential:
        group = cell.sequential[0][1]
        values[group.args[0]] = bool(stored)
        if len(group.args) > 1:
            values[group.args[1]] = not stored
    for name, function in cell.function.items():  # `when` conditions may name outputs
        if function:
            values[name] = liberty.evaluate(function, values)
    input_pj = 0.0
    for arc in cell.power:
        if arc['pin'] == pin and arc['related'] in (None, pin) and pin not in cell.outputs:
            if _matches(arc['when'], values) and arc[edge] is not None:
                input_pj += arc[edge].lookup(slew_ns, 0.0)
    parts = []
    for output, direction in changes.items():
        output_load = loads.get(output, 0.0)
        energy_pj = input_pj if not parts else 0.0
        width_ns = 2.0 * slew_ns
        for arc in cell.power:
            if arc['pin'] == output and arc['related'] == pin and _matches(arc['when'], values):
                if arc[direction] is not None:
                    energy_pj += arc[direction].lookup(slew_ns, output_load)
                    break
        arc = _timing_arc(cell, output, pin, edge, direction, values)
        if arc and arc[direction] is not None:
            transition = arc[direction].lookup(slew_ns, output_load)
            delay_table = arc['delay_' + direction]
            delay = delay_table.lookup(slew_ns, output_load) if delay_table is not None else transition
            width_ns = max(delay, 0.0) + transition
        switching_pj = output_load * VDD * VDD
        if convention == 'half':
            energy_pj += 0.5 * switching_pj
        elif convention == 'rise' and direction == 'rise':
            energy_pj += switching_pj
        parts.append((energy_pj * 1e-12 / VDD, width_ns * 1e-9))
    if not parts:
        parts.append((input_pj * 1e-12 / VDD, 2.0 * slew_ns * 1e-9))
    return parts, changes


def ground_parts(parts, changes, load_pf):
    """Rough ground-pin triangles from `event_parts`' supply triangles, by charge conservation.

    Over one event the ground pin carries the supply charge less what the output's
    load keeps: a rising output keeps C*V on its load (taken from the supply), a
    falling one empties C*V into ground. So each changing output's triangle moves
    by -C*V (rising) or +C*V (falling); the input pin's own energy stays with the
    first triangle, as on the supply side. Same widths and times. Like the supply
    triangles (whose library energies can be negative), a moved triangle keeps its
    sign: clamping only some of them would break the balance of a rise and a fall.
    """
    if not changes:
        return list(parts)
    loads = load_pf if isinstance(load_pf, dict) else {name: load_pf for name in changes}
    moved = []
    for (charge, width), (output, direction) in zip(parts, changes.items()):
        load_charge = loads.get(output, 0.0) * 1e-12 * VDD
        charge += -load_charge if direction == 'rise' else load_charge
        moved.append((charge, width))
    return moved


def event_pulse(cell, pin, edge, state, stored, slew_ns, load_pf, convention):
    """Return (total charge in C, first triangle's width in s, output changes)."""
    parts, changes = event_parts(cell, pin, edge, state, stored, slew_ns, load_pf, convention)
    return sum(charge for charge, _ in parts), parts[0][1], changes


def triangle(charge, width, start=0.0):
    """PWL points of a triangle with the given charge (C) and base width (s)."""
    peak = 2.0 * charge / width
    return [(start, 0.0), (start + width / 2.0, peak), (start + width, 0.0)]
