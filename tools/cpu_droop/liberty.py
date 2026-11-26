"""Read a Liberty (.lib) cell library: units, pins, logic, power and timing tables.

Only the parts the CPU droop estimate needs are interpreted; everything else is
kept as raw groups and attributes so nothing is silently dropped.
"""

import bisect
import re

TOKEN = re.compile(r'"(?:[^"\\]|\\.)*"|[A-Za-z0-9_.+\-!&|^*\'\[\]\\$]+|[(){}:;,]')


class Group:
    def __init__(self, kind, args):
        self.kind, self.args = kind, args
        self.attrs = {}      # simple attribute: name -> value (last wins)
        self.complex = {}    # complex attribute: name -> list of argument lists
        self.groups = []

    def find(self, kind):
        return [group for group in self.groups if group.kind == kind]

    def name(self):
        return self.args[0] if self.args else ''

    def __repr__(self):
        return f'Group({self.kind}, {self.args})'


def _unquote(token):
    return token[1:-1].replace('\\\n', '').replace('\\"', '"') if token.startswith('"') else token


def parse(text):
    """Parse Liberty text into a tree of Groups; returns the top-level library group."""
    text = re.sub(r'/\*.*?\*/', ' ', text, flags=re.S).replace('\\\n', ' ')
    tokens = TOKEN.findall(text)
    position = 0

    def statement(parent):
        nonlocal position
        name = tokens[position]
        position += 1
        if tokens[position] == ':':
            value = tokens[position + 1]
            position += 2
            if tokens[position] == ';':
                position += 1
            parent.attrs[name] = _unquote(value)
            return
        if tokens[position] != '(':
            raise ValueError(f'unexpected token after {name}: {tokens[position]}')
        position += 1
        args = []
        while tokens[position] != ')':
            if tokens[position] != ',':
                args.append(_unquote(tokens[position]))
            position += 1
        position += 1
        if position < len(tokens) and tokens[position] == '{':
            position += 1
            group = Group(name, args)
            while tokens[position] != '}':
                statement(group)
            position += 1
            parent.groups.append(group)
        else:
            if position < len(tokens) and tokens[position] == ';':
                position += 1
            parent.complex.setdefault(name, []).append(args)

    root = Group('root', [])
    while position < len(tokens):
        statement(root)
    libraries = root.find('library')
    if len(libraries) != 1:
        raise ValueError('expected exactly one library group')
    return libraries[0]


def numbers(text):
    return [float(value) for value in re.split(r'[,\s]+', text.strip()) if value]


class Table:
    """A 1-D or 2-D lookup table with linear interpolation and edge extrapolation."""

    def __init__(self, group, templates):
        template = templates.get(group.name(), {})
        self.variables = [template.get('variable_1'), template.get('variable_2')]
        index_1 = group.complex.get('index_1') or ([template['index_1']] if 'index_1' in template else None)
        index_2 = group.complex.get('index_2') or ([template['index_2']] if 'index_2' in template else None)
        self.index_1 = numbers(index_1[0][0]) if index_1 else [0.0]
        self.index_2 = numbers(index_2[0][0]) if index_2 else None
        rows = [numbers(row) for row in group.complex['values'][0]]
        self.values = rows if self.index_2 else [[value] for value in rows[0]] if len(rows) == 1 else rows

    def lookup(self, input_transition, output_load):
        """Value at an input transition (ns) and output load (pF), by the table's own variables."""
        coordinates = {'input_transition_time': input_transition, 'input_net_transition': input_transition,
                       'total_output_net_capacitance': output_load}
        first = coordinates.get(self.variables[0], input_transition)
        if self.index_2 is None:
            return _interpolate(self.index_1, [row[0] for row in self.values], first)
        second = coordinates.get(self.variables[1], output_load)
        column = [_interpolate(self.index_2, row, second) for row in self.values]
        return _interpolate(self.index_1, column, first)


def _interpolate(xs, ys, x):
    if len(xs) == 1:
        return ys[0]
    k = min(max(bisect.bisect_right(xs, x), 1), len(xs) - 1)
    x0, x1 = xs[k - 1], xs[k]
    return ys[k - 1] + (x - x0) / (x1 - x0) * (ys[k] - ys[k - 1])


def templates(library):
    found = {}
    for kind in ('power_lut_template', 'lu_table_template'):
        for group in library.find(kind):
            entry = dict(group.attrs)
            for key in ('index_1', 'index_2'):
                if key in group.complex:
                    entry[key] = group.complex[key][0]
            found[group.name()] = entry
    return found


class Cell:
    """The parts of one cell the estimate uses."""

    def __init__(self, group, table_templates):
        self.name = group.name()
        self.leakage_nw = float(group.attrs.get('cell_leakage_power', 0.0))
        self.sequential = [(kind, sub) for kind in ('ff', 'latch', 'statetable') for sub in group.find(kind)]
        self.inputs, self.outputs = {}, {}
        for pin in group.find('pin'):
            direction = pin.attrs.get('direction')
            if direction == 'input':
                self.inputs[pin.name()] = pin
            elif direction in ('output', 'inout'):
                self.outputs[pin.name()] = pin
        self.capacitance = {name: float(pin.attrs.get('capacitance', 0.0)) for name, pin in self.inputs.items()}
        self.function = {name: pin.attrs.get('function') for name, pin in self.outputs.items()}
        self.power, self.transition = [], []
        for pin_name, pin in list(self.inputs.items()) + list(self.outputs.items()):
            for power in pin.find('internal_power'):
                self.power.append({
                    'pin': pin_name, 'related': power.attrs.get('related_pin'), 'when': power.attrs.get('when'),
                    'rise': _table(power, 'rise_power', table_templates),
                    'fall': _table(power, 'fall_power', table_templates)})
        for pin_name, pin in self.outputs.items():
            for timing in pin.find('timing'):
                if timing.attrs.get('timing_type', 'combinational') in ('combinational', 'rising_edge', 'falling_edge',
                                                                        'combinational_rise', 'combinational_fall',
                                                                        'three_state_enable', 'three_state_disable',
                                                                        'preset', 'clear'):
                    self.transition.append({
                        'pin': pin_name, 'related': timing.attrs.get('related_pin'), 'when': timing.attrs.get('when'),
                        'sense': timing.attrs.get('timing_sense'),
                        'rise': _table(timing, 'rise_transition', table_templates),
                        'fall': _table(timing, 'fall_transition', table_templates),
                        'delay_rise': _table(timing, 'cell_rise', table_templates),
                        'delay_fall': _table(timing, 'cell_fall', table_templates)})


def _table(group, kind, table_templates):
    found = group.find(kind)
    return Table(found[0], table_templates) if found else None


def load(path):
    """Return (library attributes, {cell name: Cell})."""
    with open(path) as handle:
        library = parse(handle.read())
    table_templates = templates(library)
    cells = {group.name(): Cell(group, table_templates) for group in library.find('cell')}
    units = {key: library.attrs.get(key) for key in ('time_unit', 'voltage_unit', 'leakage_power_unit')}
    units['capacitive_load_unit'] = library.complex.get('capacitive_load_unit', [[None, None]])[0]
    units['nom_voltage'] = float(library.attrs.get('nom_voltage', 'nan'))
    return units, cells


# --- Boolean expressions (Liberty function / when strings) -------------------------------

def _expression_tokens(text):
    return re.findall(r"[A-Za-z_][A-Za-z0-9_\[\]]*|[!&|^*+'()]|[01]", text)


def evaluate(text, values):
    """Evaluate a Liberty boolean expression with variables from `values` (name -> bool)."""
    tokens = _expression_tokens(text)
    position = 0

    def peek():
        return tokens[position] if position < len(tokens) else None

    def take():
        nonlocal position
        position += 1
        return tokens[position - 1]

    def primary():
        token = take()
        if token == '!':
            result = not primary()
        elif token == '(':
            result = disjunction()
            take()  # ')'
        elif token in ('0', '1'):
            result = token == '1'
        else:
            result = bool(values[token])
        while peek() == "'":
            take()
            result = not result
        return result

    # Liberty precedence: inversion, then XOR, then AND, then OR.
    def exclusive():
        result = primary()
        while peek() == '^':
            take()
            result = result != primary()
        return result

    def conjunction():
        result = exclusive()
        while peek() in ('&', '*') or (peek() is not None and peek() not in ('|', '+', ')')):
            if peek() in ('&', '*'):
                take()
            result = exclusive() and result
        return result

    def disjunction():
        result = conjunction()
        while peek() in ('|', '+'):
            take()
            result = conjunction() or result
        return result

    value = disjunction()
    if position != len(tokens):
        raise ValueError(f'unparsed expression: {text}')
    return value


def variables(text):
    return sorted({token for token in _expression_tokens(text or '') if re.match(r'[A-Za-z_]', token)})
