"""ngspice decks for one input change of one cell, following the accepted model's conventions.

One ideal 1.8 V source feeds VPWR and (through a 0 V source) VPB; its current
is the cell's supply current. VGND and VNB are grounded through a 0 V source
(VNB through a second one in series), whose current is the cell's ground
current; both currents are saved. Inputs are ideal
piecewise-linear sources; the measured change is a linear ramp of full length
slew / (upper - lower slew threshold) centred on ORIGIN_S. Each output has a
grounded load capacitor (none when the load is zero). Flip-flops are prepared
by `preparation`; everything is quiet for at least 10 ns before the event.
"""

import itertools
import re

from cpu_droop import liberty

VDD = 1.8
ORIGIN_S = 19e-9
STOP_S = 30e-9
# Preparation moves end at 1, 2, ... ns (at most 9 ns), each with a 50 ps ramp.
FIRST_MOVE_S, MOVE_SPACING_S, MOVE_RAMP_S, MAX_MOVES = 1e-9, 1e-9, 50e-12, 9
SLEW_FRACTION = 0.6        # the library's 20% to 80% slew thresholds
SUPPLY_PORTS = ('VGND', 'VNB', 'VPB', 'VPWR')
# The accepted reference policy's levels: level 0 is used for curves, level 1
# (half the maximum step) only to measure numerical error.
LEVELS = {0: 0.25e-12, 1: 0.125e-12}
OPTIONS = ('.option method=gear reltol=7.5e-7 abstol=1e-12 chgtol=4e-22 vntol=1e-6 trtol=1\n'
           '.option itl4=1000000\n')


def subckt_ports(spice_text, cell_name):
    for line in spice_text.splitlines():
        words = line.split()
        if len(words) > 1 and words[0].lower() == '.subckt' and words[1] == cell_name:
            return words[2:]
    raise ValueError(f'no .subckt {cell_name}')


def _flop(cell):
    if len(cell.sequential) != 1 or cell.sequential[0][0] != 'ff':
        raise ValueError(f'{cell.name}: only cells with one edge-triggered flip-flop are supported')
    return cell.sequential[0][1]


def _names(expression):
    return set(re.findall(r'[A-Za-z_][A-Za-z0-9_]*', expression))


def next_stored(cell, before, after, stored):
    """The stored bit after the inputs change from `before` to `after`."""
    group = _flop(cell)
    values = dict(before)
    values[group.args[0]] = stored
    if len(group.args) > 1:
        values[group.args[1]] = not stored
    clear, preset = group.attrs.get('clear'), group.attrs.get('preset')
    if clear and liberty.evaluate(clear, after):
        return False
    if preset and liberty.evaluate(preset, after):
        return True
    clock = group.attrs['clocked_on']
    if not liberty.evaluate(clock, before) and liberty.evaluate(clock, after):
        return bool(liberty.evaluate(group.attrs['next_state'], values))
    return stored


def preparation(cell, event):
    """Return (initial input levels, [(pin, level), ...] moves) that reach the event's pre-state.

    Combinational cells start at the pre-event inputs. A flip-flop starts with its
    clock inactive and its clear (else preset) active, releases it, stores the
    wanted bit with one clock edge, sets the pre-event clock level (with data
    that stores the same bit again if that is a clock edge), then the data
    pins, then the clear and preset pins.
    """
    before = dict(event['before'])
    inputs = sorted(cell.inputs)
    if not cell.sequential:
        return before, []
    group = _flop(cell)
    clock_expr, clear, preset = group.attrs['clocked_on'], group.attrs.get('clear'), group.attrs.get('preset')
    clock_pins = sorted(_names(clock_expr) & set(inputs))
    async_pins = sorted((_names(clear or '') | _names(preset or '')) & set(inputs))
    data_pins = [pin for pin in inputs if pin not in clock_pins and pin not in async_pins]
    target = bool(event['stored'])

    def assignments(pins):
        for bits in itertools.product((False, True), repeat=len(pins)):
            yield dict(zip(pins, bits))

    def find(pins, base, test):
        for choice in assignments(pins):
            if test({**base, **choice}):
                return choice
        raise ValueError(f'{cell.name}: no input assignment reaches the preparation step')

    state = {pin: False for pin in inputs}
    state.update(find(clock_pins, state, lambda v: not liberty.evaluate(clock_expr, v)))
    if clear:
        state.update(find(async_pins, state, lambda v: liberty.evaluate(clear, v)
                          and not (preset and liberty.evaluate(preset, v))))
        stored = False
    elif preset:
        state.update(find(async_pins, state, lambda v: liberty.evaluate(preset, v)))
        stored = True
    else:
        stored = None  # unknown until a clock edge stores the wanted bit
    initial = dict(state)
    moves = []

    def move_to(levels):
        nonlocal stored
        for pin in sorted(levels):
            if state[pin] != levels[pin]:
                after = {**state, pin: levels[pin]}
                stored = next_stored(cell, state, after, stored) if stored is not None else stored
                state[pin] = levels[pin]
                moves.append((pin, levels[pin]))

    def inactive_async(v):
        return not (clear and liberty.evaluate(clear, v)) and not (preset and liberty.evaluate(preset, v))

    if async_pins:
        move_to(find(async_pins, state, inactive_async))

    def stores_target(v):
        values = {**v, group.args[0]: stored if stored is not None else False}
        other = {**v, group.args[0]: not values[group.args[0]]}
        if len(group.args) > 1:
            values[group.args[1]] = not values[group.args[0]]
            other[group.args[1]] = not other[group.args[0]]
        ok = liberty.evaluate(group.attrs['next_state'], values) == target
        return ok and (stored is not None or liberty.evaluate(group.attrs['next_state'], other) == target)

    if stored is None or stored != target:
        move_to(find(data_pins, state, stores_target))
        move_to(find(clock_pins, state, lambda v: liberty.evaluate(clock_expr, v)))
        if stored is None:
            stored = target
        move_to(find(clock_pins, state, lambda v: not liberty.evaluate(clock_expr, v)))
    wanted_clock = {pin: before[pin] for pin in clock_pins}
    if liberty.evaluate(clock_expr, {**state, **wanted_clock}):
        move_to(find(data_pins, state, stores_target))
    move_to(wanted_clock)
    move_to({pin: before[pin] for pin in data_pins})
    move_to({pin: before[pin] for pin in async_pins})
    if state != before or stored != target:
        raise ValueError(f'{cell.name}: preparation reached {state}, stored {stored}, '
                         f'not {before}, stored {target}')
    if len(moves) > MAX_MOVES:
        raise ValueError(f'{cell.name}: preparation needs {len(moves)} moves, too many before the event')
    return initial, moves


def input_sources(cell, event, slew_s):
    """PWL points [(t_s, volts), ...] for every input."""
    initial, moves = preparation(cell, event)
    points = {pin: [(0.0, VDD if initial[pin] else 0.0)] for pin in sorted(cell.inputs)}
    for k, (pin, level) in enumerate(moves):
        end = FIRST_MOVE_S + k * MOVE_SPACING_S
        old = points[pin][-1][1]
        points[pin] += [(end - MOVE_RAMP_S, old), (end, VDD if level else 0.0)]
    full_ramp = slew_s / SLEW_FRACTION
    pin = event['pin']
    old = points[pin][-1][1]
    new = VDD if event['edge'] == 'rise' else 0.0
    if old == new:
        raise ValueError(f'{cell.name}: event pin {pin} already sits at its after level')
    points[pin] += [(ORIGIN_S - full_ramp / 2, old), (ORIGIN_S + full_ramp / 2, new)]
    for pin in points:
        points[pin].append((STOP_S, points[pin][-1][1]))
    return points


def deck(cell, ports, includes, event, slew_s, load_f, level):
    """The deck text. `includes` are device-model files then the cell netlist, in order."""
    step = LEVELS[level]
    lines = [f'* droop cell_char: {cell.name} {event["pin"]} {event["edge"]} slew {slew_s:.6e} s '
             f'load {load_f:.6e} F level {level}', '.option scale=1.0u']
    lines += [f'.include "{path}"' for path in includes]
    lines += ['.temp 25', OPTIONS.rstrip('\n'),
              f'V_VPWR VPWR 0 DC {VDD}', 'V_VPB VPB VPWR DC 0', 'V_VGND VGND 0 DC 0', 'V_VNB VNB VGND DC 0']
    for pin, points in input_sources(cell, event, slew_s).items():
        pwl = ' '.join(f'{t:.17e} {v:.17e}' for t, v in points)
        lines.append(f'V_IN_{pin} IN_{pin} 0 PWL({pwl})')
    nodes = []
    for port in ports:
        if port in SUPPLY_PORTS:
            nodes.append(port)
        elif port in cell.inputs:
            nodes.append(f'IN_{port}')
        elif port in cell.outputs:
            nodes.append(f'OUT_{port}')
        else:
            raise ValueError(f'{cell.name}: netlist port {port} is not a Liberty pin')
    if sorted(set(ports) - set(SUPPLY_PORTS)) != sorted(set(cell.inputs) | set(cell.outputs)):
        raise ValueError(f'{cell.name}: netlist ports {ports} do not match the Liberty pins')
    lines.append(f'XUUT {" ".join(nodes)} {cell.name}')
    if load_f > 0:
        lines += [f'C_LOAD_{name} OUT_{name} 0 {load_f:.17e}' for name in sorted(cell.outputs)]
    saved = ' '.join(['time', 'i(v_vpwr)', 'i(v_vgnd)'] + [f'v(out_{name.lower()})' for name in sorted(cell.outputs)]
                     + [f'v(in_{pin.lower()})' for pin in sorted(cell.inputs)])
    lines += [f'.tran {step:.6e} {STOP_S:.6e} 0 {step:.6e}', '.control', 'set filetype=binary',
              'run', f'write trace.raw {saved}', '.endc', '.end']
    return '\n'.join(lines) + '\n'


def expected_outputs(cell, event):
    """{output: (level before, level after)} from the Liberty functions."""
    before = dict(event['before'])
    after = {**before, event['pin']: event['edge'] == 'rise'}
    result = {}
    for name, function in cell.function.items():
        if not function:
            continue
        values_before, values_after = dict(before), dict(after)
        if cell.sequential:
            group = _flop(cell)
            stored_after = next_stored(cell, before, after, bool(event['stored']))
            for values, bit in ((values_before, bool(event['stored'])), (values_after, stored_after)):
                values[group.args[0]] = bit
                if len(group.args) > 1:
                    values[group.args[1]] = not bit
        result[name] = (bool(liberty.evaluate(function, values_before)),
                        bool(liberty.evaluate(function, values_after)))
    return result
