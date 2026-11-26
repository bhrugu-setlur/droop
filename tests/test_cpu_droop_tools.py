# Protects the CPU droop estimate's helpers with synthetic data (no Icarus, OpenROAD or model).

from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools'))

from cpu_droop import liberty, pulses, step4_events, vmodels  # noqa: E402

LIBRARY = r'''
library (tiny) {
  time_unit : "1ns";
  voltage_unit : "1V";
  leakage_power_unit : "1nW";
  capacitive_load_unit(1.0, "pf");
  nom_voltage : 1.8;
  power_lut_template ("energy") {
    variable_1 : "input_transition_time";
    variable_2 : "total_output_net_capacitance";
    index_1("0.1, 0.2");
    index_2("0.01, 0.02");
  }
  /* an input-pin table with one variable */
  power_lut_template ("pin") { variable_1 : "input_transition_time"; index_1("0.1, 0.2"); }
  cell ("inv") {
    cell_leakage_power : 1.0;
    pin ("A") { direction : "input"; capacitance : 0.002; }
    pin ("Y") {
      direction : "output";
      function : "!A";
      internal_power () {
        related_pin : "A";
        rise_power ("energy") { values("0.010, 0.012", \
                                       "0.014, 0.016"); }
        fall_power ("energy") { values("-0.009, -0.018", "-0.008, -0.017"); }
      }
      timing () {
        related_pin : "A"; timing_sense : "negative_unate";
        cell_rise ("energy") { values("0.03, 0.05", "0.04, 0.06"); }
        cell_fall ("energy") { values("0.02, 0.04", "0.03, 0.05"); }
        rise_transition ("energy") { values("0.05, 0.07", "0.06, 0.08"); }
        fall_transition ("energy") { values("0.04, 0.06", "0.05, 0.07"); }
      }
    }
  }
  cell ("ha") {
    pin ("A") { direction : "input"; capacitance : 0.002; }
    pin ("B") { direction : "input"; capacitance : 0.002; }
    pin ("SUM") {
      direction : "output"; function : "(A&!B) | (!A&B)";
      internal_power () { related_pin : "A";
        rise_power ("energy") { values("0.010, 0.010", "0.010, 0.010"); }
        fall_power ("energy") { values("0.004, 0.004", "0.004, 0.004"); } }
      /* two arcs from A, told apart only by timing sense */
      timing () { related_pin : "A"; timing_sense : "positive_unate";
        cell_rise ("energy") { values("0.03, 0.03", "0.03, 0.03"); }
        cell_fall ("energy") { values("0.03, 0.03", "0.03, 0.03"); }
        rise_transition ("energy") { values("0.02, 0.02", "0.02, 0.02"); }
        fall_transition ("energy") { values("0.02, 0.02", "0.02, 0.02"); } }
      timing () { related_pin : "A"; timing_sense : "negative_unate";
        cell_rise ("energy") { values("0.06, 0.06", "0.06, 0.06"); }
        cell_fall ("energy") { values("0.06, 0.06", "0.06, 0.06"); }
        rise_transition ("energy") { values("0.04, 0.04", "0.04, 0.04"); }
        fall_transition ("energy") { values("0.04, 0.04", "0.04, 0.04"); } }
    }
    pin ("COUT") {
      direction : "output"; function : "(A&B)";
      internal_power () { related_pin : "A";
        rise_power ("energy") { values("0.030, 0.030", "0.030, 0.030"); }
        fall_power ("energy") { values("0.006, 0.006", "0.006, 0.006"); } }
      timing () { related_pin : "A";
        rise_transition ("energy") { values("0.5, 0.5", "0.5, 0.5"); }
        fall_transition ("energy") { values("0.5, 0.5", "0.5, 0.5"); } }
    }
  }
  cell ("dff") {
    ff ("IQ", "IQ_N") { clocked_on : "CLK"; next_state : "(D&DE) | (IQ&!DE)"; clear : "!RESET_B"; }
    pin ("CLK") {
      direction : "input"; capacitance : 0.001;
      internal_power () { rise_power ("pin") { values("0.003, 0.005"); } fall_power ("pin") { values("0.001, 0.001"); } }
    }
    pin ("D") { direction : "input"; capacitance : 0.001; }
    pin ("DE") { direction : "input"; capacitance : 0.001; }
    pin ("RESET_B") { direction : "input"; capacitance : 0.001; }
    pin ("Q") { direction : "output"; function : "IQ"; }
  }
}
'''


def load_library():
    with tempfile.TemporaryDirectory() as temporary:
        path = Path(temporary) / 'tiny.lib'
        path.write_text(LIBRARY)
        return liberty.load(str(path))


class LibertyTests(unittest.TestCase):
    # Units, pins, functions, tables and continuation lines are read.
    def test_reads_cells_and_tables(self):
        units, cells = load_library()
        self.assertEqual(units['time_unit'], '1ns')
        inverter = cells['inv']
        self.assertEqual(inverter.capacitance, {'A': 0.002})
        self.assertEqual(inverter.function, {'Y': '!A'})
        arc = inverter.power[0]
        self.assertAlmostEqual(arc['rise'].lookup(0.15, 0.015), 0.013)
        self.assertAlmostEqual(arc['rise'].lookup(0.1, 0.01), 0.010)
        clock = [p for p in cells['dff'].power if p['pin'] == 'CLK'][0]
        self.assertAlmostEqual(clock['rise'].lookup(0.15, 0.0), 0.004)

    # Boolean expressions follow Liberty operators.
    def test_evaluates_expressions(self):
        self.assertTrue(liberty.evaluate('(D&DE) | (IQ&!DE)', {'D': 0, 'DE': 0, 'IQ': 1}))
        self.assertFalse(liberty.evaluate("A'", {'A': 1}))
        self.assertTrue(liberty.evaluate('A B', {'A': 1, 'B': 1}))
        self.assertTrue(liberty.evaluate('A ^ B', {'A': 1, 'B': 0}))
        self.assertFalse(liberty.evaluate('A ^ B & C', {'A': 1, 'B': 0, 'C': 0}))  # XOR binds before AND
        self.assertEqual(vmodels.verilog_expression('A^B&C'), '((A ^ B) & C)')


# Charges (about 1e-15 C) and times (about 1e-10 s) are compared with explicit tolerances:
# assertAlmostEqual's default would accept any difference below 5e-8.
CHARGE = 1e-24
TIME = 1e-21


class PulseTests(unittest.TestCase):
    # The 'half' reading adds C*V^2/2 on every output edge; 'rise' adds C*V^2 on rising only.
    def test_energy_readings(self):
        _, cells = load_library()
        inverter, load = cells['inv'], 0.01
        rise_half, width, changes = pulses.event_pulse(inverter, 'A', 'fall', {'A': True}, None, 0.1, load, 'half')
        self.assertEqual(changes, {'Y': 'rise'})
        self.assertAlmostEqual(rise_half, (0.010 + 0.5 * load * 1.8 ** 2) * 1e-12 / 1.8, delta=CHARGE)
        self.assertAlmostEqual(width, (0.03 + 0.05) * 1e-9, delta=TIME)  # delay + output transition
        fall_half, width, _ = pulses.event_pulse(inverter, 'A', 'rise', {'A': False}, None, 0.1, load, 'half')
        self.assertAlmostEqual(fall_half, (-0.009 + 0.5 * load * 1.8 ** 2) * 1e-12 / 1.8, delta=CHARGE)
        self.assertAlmostEqual(width, (0.02 + 0.04) * 1e-9, delta=TIME)
        fall_rise, _, _ = pulses.event_pulse(inverter, 'A', 'rise', {'A': False}, None, 0.1, load, 'rise')
        self.assertAlmostEqual(fall_rise, -0.009 * 1e-12 / 1.8, delta=CHARGE)

    # Flip-flops change only on a firing clock edge, and clear wins.
    def test_flip_flop_outputs(self):
        _, cells = load_library()
        flop = cells['dff']
        state = {'CLK': False, 'D': True, 'DE': True, 'RESET_B': True}
        self.assertEqual(pulses.output_changes(flop, 'CLK', 'rise', state, False), {'Q': 'rise'})
        self.assertEqual(pulses.output_changes(flop, 'D', 'fall', state, False), {})
        hold = dict(state, DE=False)
        self.assertEqual(pulses.output_changes(flop, 'CLK', 'rise', hold, True), {})
        self.assertEqual(pulses.output_changes(flop, 'RESET_B', 'fall', state, True), {'Q': 'fall'})
        charge, width, _ = pulses.event_pulse(flop, 'CLK', 'rise', hold, True, 0.1, 0.0, 'half')
        self.assertAlmostEqual(charge, 0.003e-12 / 1.8, delta=CHARGE)
        self.assertAlmostEqual(width, 0.2e-9, delta=TIME)  # no output change: twice the input slew

    # Each changing output gets its own triangle with its own load and width; the width
    # comes from the arc whose timing sense matches the change.
    def test_two_outputs_get_separate_triangles(self):
        _, cells = load_library()
        adder = cells['ha']
        loads = {'SUM': 0.001, 'COUT': 0.1}
        parts, changes = pulses.event_parts(adder, 'A', 'rise', {'A': False, 'B': True}, None, 0.1, loads, 'half')
        self.assertEqual(changes, {'SUM': 'fall', 'COUT': 'rise'})
        by_width = sorted(parts, key=lambda part: part[1])
        self.assertAlmostEqual(by_width[0][1], (0.06 + 0.04) * 1e-9, delta=TIME)  # negative-unate arc
        self.assertAlmostEqual(by_width[0][0], (0.004 + 0.5 * 0.001 * 1.8 ** 2) * 1e-12 / 1.8, delta=CHARGE)
        self.assertAlmostEqual(by_width[1][1], 2 * 0.5e-9, delta=TIME)  # no delay table: twice the transition
        self.assertAlmostEqual(by_width[1][0], (0.030 + 0.5 * 0.1 * 1.8 ** 2) * 1e-12 / 1.8, delta=CHARGE)
        parts, changes = pulses.event_parts(adder, 'A', 'rise', {'A': False, 'B': False}, None, 0.1, loads, 'half')
        self.assertEqual(changes, {'SUM': 'rise'})
        self.assertAlmostEqual(parts[0][1], (0.03 + 0.02) * 1e-9, delta=TIME)  # positive-unate arc

    # Ground triangles: the supply charge less C*V for a rising output, plus C*V for a falling one
    # (each output with its own load), keeping their sign; no output change leaves it alone.
    def test_ground_parts_conserve_charge(self):
        _, cells = load_library()
        inverter, load = cells['inv'], 0.01
        for edge, before, sign in (('fall', {'A': True}, -1), ('rise', {'A': False}, 1)):
            parts, changes = pulses.event_parts(inverter, 'A', edge, before, None, 0.1, load, 'half')
            ground = pulses.ground_parts(parts, changes, {'Y': load})
            self.assertEqual(len(ground), 1)
            self.assertAlmostEqual(ground[0][0], parts[0][0] + sign * load * 1e-12 * 1.8, delta=CHARGE)
            self.assertEqual(ground[0][1], parts[0][1])
        # A rise and a fall together carry the same charge on both pins, so a negative triangle stays.
        rise, rise_changes = pulses.event_parts(inverter, 'A', 'fall', {'A': True}, None, 0.1, 0.1, 'half')
        fall, fall_changes = pulses.event_parts(inverter, 'A', 'rise', {'A': False}, None, 0.1, 0.1, 'half')
        moved_rise = pulses.ground_parts(rise, rise_changes, 0.1)[0][0]
        self.assertLess(moved_rise, 0.0)
        self.assertAlmostEqual(moved_rise + pulses.ground_parts(fall, fall_changes, 0.1)[0][0],
                               rise[0][0] + fall[0][0], delta=CHARGE)
        adder = cells['ha']
        loads = {'SUM': 0.001, 'COUT': 0.1}
        parts, changes = pulses.event_parts(adder, 'A', 'rise', {'A': False, 'B': True}, None, 0.1, loads, 'half')
        ground = pulses.ground_parts(parts, changes, loads)
        for (supply, _), (moved, _), (output, direction) in zip(parts, ground, changes.items()):
            shift = loads[output] * 1e-12 * 1.8 * (-1 if direction == 'rise' else 1)
            self.assertAlmostEqual(moved, supply + shift, delta=CHARGE)
        flop = cells['dff']
        hold = {'CLK': False, 'D': True, 'DE': False, 'RESET_B': True}
        parts, changes = pulses.event_parts(flop, 'CLK', 'rise', hold, True, 0.1, 0.0, 'half')
        self.assertEqual(pulses.ground_parts(parts, changes, 0.5), parts)

    def test_triangle_holds_its_charge(self):
        points = pulses.triangle(2e-15, 1e-10, 5e-11)
        charge = sum((b[0] - a[0]) * (a[1] + b[1]) / 2 for a, b in zip(points, points[1:]))
        self.assertAlmostEqual(charge, 2e-15, delta=1e-27)


class ModelTests(unittest.TestCase):
    # Generated models: zero-delay logic and flops that update 1 ps after the clock.
    def test_generated_verilog(self):
        _, cells = load_library()
        self.assertIn('assign Y = (~A);', vmodels.cell_module(cells['inv']))
        flop = vmodels.cell_module(cells['dff'])
        self.assertIn('always @(posedge droop_clock or posedge droop_clear)', flop)
        self.assertIn("if (droop_clear) IQ <= #1 1'b0;", flop)
        self.assertIn('else IQ <= #1 (((D & DE)) | ((IQ & (~DE))));', flop)
        self.assertIn("initial IQ = 1'b0;", flop)


class EventBuildTests(unittest.TestCase):
    # Falling-edge clock arrivals shift back by half a period, two inputs replay in
    # arrival order, model events need a matching key and a legal slew and load,
    # and changes after the window are dropped.
    def test_instance_events(self):
        _, cells = load_library()
        flop = cells['dff']
        rows = {
            'CLK': {'arrival_rise_ns': '1.0', 'arrival_fall_ns': '51.0', 'slew_rise_ns': '0.1', 'slew_fall_ns': '0.1'},
            'D': {'arrival_rise_ns': '3.0', 'arrival_fall_ns': '3.0', 'slew_rise_ns': '0.1', 'slew_fall_ns': '0.1'},
            'DE': {'arrival_rise_ns': '-inf', 'arrival_fall_ns': '', 'slew_rise_ns': '0.1', 'slew_fall_ns': '0.1'},
            'RESET_B': {'arrival_rise_ns': '', 'arrival_fall_ns': '', 'slew_rise_ns': '0.1', 'slew_fall_ns': '0.1'},
        }
        variables = {
            'CLK': [(0, 'x', '0'), (50000, '0', '1'), (100000, '1', '0')],
            'D': [(0, 'x', '0'), (50001, '0', '1')],
            'DE': [(0, 'x', '1'), (160000, '1', '0')],
            'RESET_B': [(0, 'x', '1')],
            'IQ': [(0, 'x', '0')],
        }
        model_key = ('dff', 'clk', 'rise', (('clk', 'low'), ('d', 'low'), ('de', 'high'), ('reset_b', 'high')), 'low')
        legal = {'dff': {'legal_slew': {'minimum_s': 1e-11, 'maximum_s': 1.5e-9},
                         'legal_load': {'minimum_f': 5e-16, 'maximum_f': 1e-12}}}
        counts = step4_events.collections.Counter()
        events = list(step4_events.instance_events(
            'dff', flop, 'node1', variables, rows.get, {'Q': 0.002}, legal, {model_key: 7}, counts))
        rising = [event for window, event in events if window == 1]
        # The clock (arrival 1.0 ns) replays before D (3.001 ns), so its key still sees D low
        # and matches the model; D has no power table here, so it is a zero-charge event.
        self.assertEqual([event[2] for event in rising], ['m'])
        self.assertEqual(rising[0][3], 7)
        self.assertAlmostEqual(rising[0][4], 1e-10, delta=1e-22)
        self.assertAlmostEqual(rising[0][5], 2e-15, delta=1e-27)
        self.assertAlmostEqual(rising[0][1], 1e-9, delta=TIME)
        self.assertEqual(counts['zero-charge events'], 1)
        falling = [event for window, event in events if window == 2]
        self.assertAlmostEqual(falling[0][1], 1e-9, delta=TIME)  # 51.0 ns arrival less half a period
        self.assertEqual(counts['after the window (dropped)'], 1)  # DE at 10 ns, untimed
        self.assertEqual(counts['untimed pin (zero-delay time used)'], 1)
        self.assertTrue(all(event[-1] == 'dff' for _, event in events))
        # The same rising clock edge with a load below the legal range uses the rough triangle.
        counts = step4_events.collections.Counter()
        rough = list(step4_events.instance_events(
            'dff', flop, 'node1', variables, rows.get, {'Q': 1e-6}, legal, {model_key: 7}, counts))
        self.assertEqual(rough[0][1][2], 't')
        self.assertEqual(counts['model cell, outside its range (rough)'], 1)

    # A rough event's ground side sits at the VGND node, at the same time and width, with the
    # load's charge moved (pulses.ground_parts): here an inverter's falling output adds C*V.
    def test_rough_ground_events(self):
        _, cells = load_library()
        inverter = cells['inv']
        rows = {'A': {'arrival_rise_ns': '1.0', 'arrival_fall_ns': '1.0', 'slew_rise_ns': '0.1', 'slew_fall_ns': '0.1'}}
        variables = {'A': [(0, 'x', '0'), (50000, '0', '1')]}
        ground = {'tables': {}, 'left_out': set(), 'node': 'g1', 'windows': step4_events.collections.defaultdict(list),
                  'counts': step4_events.collections.Counter()}
        counts = step4_events.collections.Counter()
        events = list(step4_events.instance_events('inv', inverter, 'node1', variables, rows.get, {'Y': 0.01}, {}, {},
                                                   counts, ground=ground))
        self.assertEqual(len(events), 1)
        supply = events[0][1]
        [vss] = ground['windows'][1]
        self.assertEqual((vss[0], vss[1], vss[2], vss[4]), ('g1', supply[1], 't', supply[4]))
        self.assertAlmostEqual(vss[3], supply[3] + 0.01e-12 * 1.8, delta=CHARGE)
        self.assertEqual(ground['counts']['rough'], 1)
        self.assertEqual(ground['counts']['negative rough ground triangles'], 0)
        # A rising output with a load above its library energy's share leaves a negative triangle,
        # kept and counted.
        variables = {'A': [(0, 'x', '1'), (50000, '1', '0')]}
        events = list(step4_events.instance_events('inv', inverter, 'node1', variables, rows.get, {'Y': 0.1}, {}, {},
                                                   step4_events.collections.Counter(), ground=ground))
        [negative] = ground['windows'][1][1:]
        self.assertLess(negative[3], 0.0)
        self.assertEqual(ground['counts']['negative rough ground triangles'], 1)


class EventInputTests(unittest.TestCase):
    # Grid, wiring and activity files are read with their own name forms.
    def test_reads_sinks_spef_and_vcd(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'grid.sp').write_text('* Sinks\n* Sink for a.mem\\[1\\]$x/VPWR\nI0 ITermNode_li1_10_20 0 DC 1e-9\n')
            self.assertEqual(step4_events.read_sinks(str(root / 'grid.sp')), {'a.mem[1]$x': 'ITermNode_li1_10_20'})
            (root / 'cpu.spef').write_text('*NAME_MAP\n*1 net\\[3\\]\n*D_NET *1 0.0042\n*CONN\n*END\n')
            self.assertEqual(step4_events.read_spef_caps(str(root / 'cpu.spef')), {'net[3]': 0.0042})
            (root / 'a.vcd').write_text(
                '$scope module droop_tb $end\n$scope module dut $end\n$scope module u1 $end\n'
                '$var wire 1 ! A $end\n$var wire 1 " Y $end\n$upscope $end\n$upscope $end\n$upscope $end\n'
                '$enddefinitions $end\n#0\nx!\nx"\n#50000\n1!\n0"\n#100000\n0!\n1"\n')
            changes = step4_events.read_vcd(str(root / 'a.vcd'), {'u1'})
            self.assertEqual(changes['u1']['A'], [(50000, 'x', '1'), (100000, '1', '0')])


def write_block_raw(path, times, vectors):
    """A binary ngspice raw file: time plus the given {name: values}."""
    import numpy as np
    names = ['time'] + list(vectors)
    header = (f'Title: t\nPlotname: Transient Analysis\nFlags: real\nNo. Variables: {len(names)}\n'
              f'No. Points: {len(times)}\nVariables:\n' + ''.join(f'\t{k}\t{n}\tx\n' for k, n in enumerate(names))
              + 'Binary:\n')
    columns = [np.asarray(times, dtype='<f8')] + [np.asarray(vectors[n], dtype='<f8') for n in vectors]
    Path(path).write_bytes(header.encode() + np.column_stack(columns).tobytes())


def frozen_block(root, codes, stop_s=None, droop_v=1e-3):
    """A frozen block folder with one edge and one node, run with the given ngspice exit codes."""
    import json
    from cpu_droop import step6_block
    stop_s = step6_block.STOP_S if stop_s is None else stop_s
    (root / 'nodes.json').write_text(json.dumps(['n1']))
    edge = root / 'e'
    for level in ('L0', 'L1'):
        (edge / level).mkdir(parents=True)
        write_block_raw(edge / level / 'trace.raw', [0.0, stop_s], {'v(n1)': [1.8 - 1e-3, 1.8 - 1e-3]})
    (edge / 'expected-outputs.json').write_text('{}')
    traces = {'n1': [1.8 - droop_v] * (step6_block.WINDOW_PS + 1)}
    (edge / 'droop.json').write_text(json.dumps({'windows': [{'name': 'e', 'traces_v': traces}]}))
    (root / 'contract.json').write_text(json.dumps({'edges': ['e'], 'sha256': {}, 'tool_commit': 'c',
                                                     'limits': step6_block.DESIGN_LIMITS}))
    (root / 'run.json').write_text(json.dumps({'return_codes': codes}))


class BlockTests(unittest.TestCase):
    # The check reads ngspice's exit codes and the trace's extent, and takes its limits from the contract.
    def test_check_refuses_failed_or_short_runs(self):
        import json
        from unittest import mock
        from cpu_droop import step6_block
        clean = {'commit': 'c', 'tracked_files_clean': True}
        cases = [({'e/L0': 0, 'e/L1': 0}, None, 'PASS'), ({'e/L0': 1, 'e/L1': 0}, None, 'INVALID'),
                 ({'e/L0': 0}, None, 'INVALID'), ({'e/L0': 0, 'e/L1': 0}, 13e-9, 'INVALID')]
        for codes, stop_s, outcome in cases:
            with tempfile.TemporaryDirectory() as temporary, \
                    mock.patch('cell_char.run.tool_identity', return_value=clean):
                root = Path(temporary)
                frozen_block(root, codes, stop_s)
                step6_block.check([str(root)])
                report = json.loads((root / 'check-report.json').read_text())
            self.assertEqual(report['outcome'], outcome, (codes, stop_s, report['edges'][0]['problems']))
        # Droop 1.1 mV against ngspice 1.0 mV: at the design's 10% limit, under a contract's 20%.
        for share, outcome in ((0.05, 'FAIL'), (0.2, 'PASS')):
            with tempfile.TemporaryDirectory() as temporary, \
                    mock.patch('cell_char.run.tool_identity', return_value=clean):
                root = Path(temporary)
                frozen_block(root, {'e/L0': 0, 'e/L1': 0}, droop_v=1.1e-3)
                contract = json.loads((root / 'contract.json').read_text())
                contract['limits'] = dict(contract['limits'], block_dip_share=share, node_dip_share=share,
                                          node_dip_floor_v=1e-6)
                (root / 'contract.json').write_text(json.dumps(contract))
                step6_block.check([str(root)])
                self.assertEqual(json.loads((root / 'check-report.json').read_text())['outcome'], outcome)

    # Run and check refuse another tool commit or a dirty tree; run refuses a touched frozen folder
    # before it records a start.
    def test_run_and_check_refusals(self):
        import json
        from unittest import mock
        from cpu_droop import step6_block
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            frozen_block(root, {'e/L0': 0, 'e/L1': 0})
            for identity in ({'commit': 'other', 'tracked_files_clean': True},
                             {'commit': 'c', 'tracked_files_clean': False}):
                with mock.patch('cell_char.run.tool_identity', return_value=identity):
                    with self.assertRaises(SystemExit):
                        step6_block.check([str(root)])
            contract = json.loads((root / 'contract.json').read_text())
            contract['sha256'] = {'nodes.json': '0' * 64}
            (root / 'contract.json').write_text(json.dumps(contract))
            with mock.patch('cell_char.run.tool_identity', return_value={'commit': 'c', 'tracked_files_clean': True}):
                with self.assertRaises(SystemExit):
                    step6_block.check([str(root)])
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'contract.json').write_text(json.dumps({'edges': ['e'], 'sha256': {}, 'tool_commit': 'c',
                                                             'ngspice': None}))
            for level in ('L0', 'L1'):
                (root / 'e' / level).mkdir(parents=True)
                (root / 'e' / level / 'deck.cir').write_text('* deck\n')
            (root / 'e' / 'L0' / 'run.log').write_text('left over\n')
            # A refusal must come before any simulator starts.
            with mock.patch('cell_char.run.tool_identity', return_value={'commit': 'c', 'tracked_files_clean': True}), \
                    mock.patch('subprocess.Popen', side_effect=AssertionError('ngspice started')):
                with self.assertRaises(SystemExit) as refused:
                    step6_block.run_frozen([str(root)])
            self.assertIn('e/L0 is not untouched', str(refused.exception))
            self.assertFalse((root / 'run-started.json').exists())

    # The contract fingerprints the staged netlists and models the decks include, not only the decks.
    def test_contract_files_include_staged_sources(self):
        from cpu_droop import step6_block
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'sources' / 'models').mkdir(parents=True)
            (root / 'sources' / 'models' / 'nfet.spice').write_text('x')
            (root / 'sources' / 'inv.spice').write_text('y')
            files = step6_block.contract_files(str(root), ['edge-1-rise'])
        self.assertIn('sources/inv.spice', files)
        self.assertIn(str(Path('sources', 'models', 'nfet.spice')), files)
        self.assertIn('edge-1-rise/droop.json', files)
        self.assertEqual(files[:4], ['block.json', 'grid.sp', 'grid-cut.sp', 'nodes.json'])

    # Block decks carry each level's settings and a modest per-step iteration limit (the cell decks'
    # million stalled the first frozen run).
    def test_block_deck_settings(self):
        from unittest import mock
        from cpu_droop import step6_block
        _, cells = load_library()
        with mock.patch.dict(step6_block.instance_cells, {'i1': 'inv'}):
            decks = [step6_block.block_deck({'i1': 'n1'}, cells, {'inv': ['A', 'VPWR', 'VGND', 'Y']}, ['inv.spice'],
                                            [('n1', step6_block.SUPPLY_NODE, 1.0)], {'n1': 1e-15}, {'i1': {'Y': 0.002}},
                                            {'i1': {'A': [(0.0, 0.0), (step6_block.STOP_S, 0.0)]}}, level)
                     for level in (0, 1)]
        for deck, (level, settings) in zip(decks, sorted(step6_block.BLOCK_LEVELS.items())):
            self.assertIn(f'reltol={settings["reltol"]:g} ', deck)
            self.assertIn(f'.tran {settings["step_s"]:.6e} {step6_block.STOP_S:.6e} 0 {settings["step_s"]:.6e}', deck)
            self.assertIn('.option itl4=100\n', deck)
            self.assertNotIn('itl4=1000000', deck)
            self.assertIn('Xu0 in_u0_A n1 0 out_u0_Y inv', deck)

    # Step 7: VGND and VNB go to the reduced VSS grid (prefixed names), held at 0 V by its own source.
    def test_block_deck_with_ground(self):
        from unittest import mock
        from cpu_droop import step6_block
        _, cells = load_library()
        ground = {'nodes': {'i1': 'g1'}, 'network': [('g1', step6_block.GROUND_NODE, 2.0)], 'capacitance': {'g1': 2e-15}}
        with mock.patch.dict(step6_block.instance_cells, {'i1': 'inv'}):
            deck = step6_block.block_deck({'i1': 'n1'}, cells, {'inv': ['A', 'VPWR', 'VGND', 'Y']}, ['inv.spice'],
                                          [('n1', step6_block.SUPPLY_NODE, 1.0)], {'n1': 1e-15}, {'i1': {'Y': 0.002}},
                                          {'i1': {'A': [(0.0, 0.0), (step6_block.STOP_S, 0.0)]}}, 0, ground)
        self.assertIn('Xu0 in_u0_A n1 gnd_g1 out_u0_Y inv', deck)
        self.assertIn(f'VGSUP gnd_{step6_block.GROUND_NODE} 0 DC 0', deck)
        self.assertIn(f'RG0 gnd_g1 gnd_{step6_block.GROUND_NODE} ', deck)
        self.assertIn('CGG0 gnd_g1 0 ', deck)
        self.assertIn('write trace.raw time v(n1) v(gnd_g1) v(out_u0_y)', deck)

    # A ground block passes only when the dip, the bounce and the squeeze all meet the limits.
    def test_check_with_ground(self):
        import json
        from unittest import mock
        from cpu_droop import step6_block
        clean = {'commit': 'c', 'tracked_files_clean': True}
        for droop_bounce_v, outcome in ((0.5e-3, 'PASS'), (0.8e-3, 'FAIL')):
            with tempfile.TemporaryDirectory() as temporary, \
                    mock.patch('cell_char.run.tool_identity', return_value=clean):
                root = Path(temporary)
                frozen_block(root, {'e/L0': 0, 'e/L1': 0})
                (root / 'nodes-vss.json').write_text(json.dumps(['g1']))
                (root / 'block.json').write_text(json.dumps({'cells': {'u0': {'node': 'n1', 'vss_node': 'g1'}}}))
                for level in ('L0', 'L1'):
                    write_block_raw(root / 'e' / level / 'trace.raw', [0.0, step6_block.STOP_S],
                                    {'v(n1)': [1.8 - 1e-3] * 2, 'v(gnd_g1)': [0.5e-3] * 2})
                # The ground solve's traced voltage is minus the bounce: its node sits below 0 V.
                traces = {'g1': [-droop_bounce_v] * (step6_block.WINDOW_PS + 1)}
                (root / 'e' / 'droop-vss.json').write_text(json.dumps({'windows': [{'name': 'e', 'traces_v': traces}]}))
                contract = json.loads((root / 'contract.json').read_text())
                (root / 'contract.json').write_text(json.dumps(dict(contract, ground=True)))
                step6_block.check([str(root)])
                report = json.loads((root / 'check-report.json').read_text())
                self.assertEqual(report['outcome'], outcome, report['edges'][0]['problems'])
                result = report['edges'][0]['droop_vs_ngspice']
                self.assertAlmostEqual(result['squeeze']['block_dip_v'][0], 1.5e-3, places=9)
                self.assertAlmostEqual(result['bounce']['block_dip_v'][1], droop_bounce_v, places=9)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'nodes-vss.json').write_text('[]')
            files = step6_block.contract_files(str(root), ['e'])
        self.assertIn('grid-vss.sp', files)
        self.assertIn('e/droop-vss.json', files)

    # The cut grid keeps only parts fed by a supply point and refuses to lose block nodes.
    def test_cut_grid(self):
        from cpu_droop import step6_block
        text = ('R0 N_1000_1000 N_2000_1000 R=1.0\nR1 N_2000_1000 N_3000_1000 R=1.0\n'
                'R2 N_5000_5000 N_6000_5000 R=1.0\nR3 N_3000_1000 N_99000_1000 R=1.0\n'
                'V0 N_1000_1000 0 DC 1.800000\n.END\n')
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / 'grid.sp'
            path.write_text(text)
            box = ((0.0, 10.0), (0.0, 10.0))
            resistors, supplies, nodes = step6_block.cut_grid(str(path), box, ['N_3000_1000'])
            self.assertEqual([r[0] for r in resistors], ['R0', 'R1'])  # R2 is an island, R3 leaves the box
            self.assertEqual(nodes, {'N_1000_1000', 'N_2000_1000', 'N_3000_1000'})
            with self.assertRaises(SystemExit):
                step6_block.cut_grid(str(path), box, ['N_5000_5000'])

    # Inputs hold their pre-edge level, then ramp at the event time over slew / 0.6.
    def test_input_waveforms(self):
        from cpu_droop import step6_block
        from cell_char import deck
        _, cells = load_library()
        points = step6_block.input_waveforms(cells['inv'], {'A': False}, None, [(500.0, 'A', 'rise', 0.06)])
        a = points['A']
        self.assertEqual(a[0], (0.0, 0.0))
        self.assertAlmostEqual(a[1][0], step6_block.ORIGIN_S + 500e-12 - 50e-12, delta=1e-21)
        self.assertAlmostEqual(a[2][0], step6_block.ORIGIN_S + 500e-12 + 50e-12, delta=1e-21)
        self.assertEqual(a[2][1], 1.8)
        with self.assertRaises(SystemExit):
            step6_block.input_waveforms(cells['inv'], {'A': False}, None,
                                        [(500.0, 'A', 'rise', 0.06), (520.0, 'A', 'fall', 0.06)])
        late = (step6_block.STOP_S - step6_block.ORIGIN_S) * 1e12 - 10.0
        with self.assertRaises(SystemExit):
            step6_block.input_waveforms(cells['inv'], {'A': False}, None, [(late, 'A', 'rise', 0.06)])

    # prepare stages only pinned sources and refuses misspelt options, before reading anything else.
    def test_prepare_refuses_unpinned_sources(self):
        import hashlib
        import json
        from cpu_droop import step6_block
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'cells.lib').write_text('pinned')
            (root / 'other.lib').write_text('edited')
            (root / 'model.spice').write_text('* model')
            digest = hashlib.sha256(b'pinned').hexdigest()
            sources = {'liberty': {'path': 'cells.lib', 'sha256': digest}, 'companions': [], 'cells': {},
                       'models': [{'path': 'model.spice', 'sha256': hashlib.sha256(b'* model').hexdigest(),
                                   'stage': 'model.spice'}]}
            (root / 'sources.json').write_text(json.dumps(sources))
            args = [str(root / 'sources.json'), 'extract', 'step2', 'events.json', str(root / 'out'), '--edges', 'e']
            with self.assertRaises(SystemExit):
                step6_block.prepare([str(root / 'other.lib')] + args)
            with self.assertRaises(SystemExit):
                step6_block.prepare([str(root / 'cells.lib')] + args + ['--ngspise', 'x'])
            (root / 'model.spice').write_text('* edited model')
            with self.assertRaises(ValueError):
                step6_block.prepare([str(root / 'cells.lib')] + args)
            self.assertFalse((root / 'out').exists())

    # The comparison measures the block's largest dip, its node and time, and every node's dip.
    def test_compare_traces(self):
        from cpu_droop import step6_block
        import numpy as np
        t = np.arange(11) * 1e-12
        ref = {'a': (t, np.array([0, 1, 4, 2, 0, 0, 0, 0, 0, 0, 0]) * 1e-3), 'b': (t, np.zeros(11))}
        can = {'a': (t, np.array([0, 1, 3.8, 2, 0, 0, 0, 0, 0, 0, 0]) * 1e-3), 'b': (t, np.full(11, 0.1e-3))}
        result = step6_block.compare_traces(ref, can)
        self.assertEqual(result['worst_node'], ['a', 'a'])
        self.assertAlmostEqual(result['ratios']['block_dip'], 0.2e-3 / 0.4e-3)
        self.assertAlmostEqual(result['ratios']['node_dip'], 0.5)   # 0.2 mV against max(0.4 mV, 0.2 mV)
        self.assertEqual(result['ratios']['peak_time'], 0.0)


class GridReductionTests(unittest.TestCase):
    # Eliminating the resistive nodes keeps the kept nodes' response exactly.
    def test_reduction_is_exact(self):
        from cpu_droop import step6_block
        import numpy as np
        resistors = [['R0', 'S', 'a', 'R=0.5'], ['R1', 'a', 'k1', 'R=2.0'], ['R2', 'a', 'b', 'R=1.0'],
                     ['R3', 'b', 'k2', 'R=3.0'], ['R4', 'k1', 'k2', 'R=4.0'], ['R5', 'b', 'S', 'R=6.0']]
        network, check = step6_block.reduce_grid(resistors, [['V0', 'S', '0', 'DC', '1.8']], {'k1', 'k2'})
        self.assertLess(check, 1e-12)
        # 1 A drawn at k1 by hand: nodal analysis of the full network.
        g = {('S', 'a'): 2.0, ('a', 'k1'): 0.5, ('a', 'b'): 1.0, ('b', 'k2'): 1 / 3, ('k1', 'k2'): 0.25, ('b', 'S'): 1 / 6}
        names = ['a', 'b', 'k1', 'k2']
        m = np.zeros((4, 4))
        for (x, y), c in g.items():
            for p_, q in ((x, y), (y, x)):
                if p_ != 'S':
                    m[names.index(p_), names.index(p_)] += c
                    if q != 'S':
                        m[names.index(p_), names.index(q)] -= c
        full = np.linalg.solve(m, np.array([0, 0, -1.0, 0]))
        small_names = ['k1', 'k2']
        r = np.zeros((2, 2))
        for a, b, ohms in network:
            c = 1 / ohms
            i = small_names.index(a)
            r[i, i] += c
            if b in small_names:
                j = small_names.index(b)
                r[j, j] += c
                r[i, j] -= c
                r[j, i] -= c
        small = np.linalg.solve(r, np.array([-1.0, 0]))
        np.testing.assert_allclose(small, full[2:], rtol=1e-12)


class BlockOutputTests(unittest.TestCase):
    # Expected outputs follow the Liberty functions through a window's changes, flops included.
    def test_expected_outputs(self):
        from cpu_droop import step6_block
        _, cells = load_library()
        flop = cells['dff']
        state = {'CLK': False, 'D': True, 'DE': True, 'RESET_B': True}
        self.assertEqual(step6_block.expected_outputs(flop, state, False, [(100.0, 'CLK', 'rise', 0.05)]),
                         {'Q': (False, True)})
        self.assertEqual(step6_block.expected_outputs(flop, dict(state, DE=False), True,
                                                      [(100.0, 'CLK', 'rise', 0.05), (300.0, 'CLK', 'fall', 0.05)]),
                         {'Q': (True, True)})
        self.assertEqual(step6_block.expected_outputs(cells['inv'], {'A': False}, None, [(5.0, 'A', 'rise', 0.05)]),
                         {'Y': (True, False)})


class Step7SqueezeTests(unittest.TestCase):
    # The bound adds each cell's worst dip and worst bounce; the squeeze adds them at the same
    # step, so it is never above the bound, and the ground "droop" is read as the bounce.
    def test_bound_and_squeeze(self):
        import json
        from cpu_droop import step7_squeeze
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            extract = root / 'extract'
            extract.mkdir()
            (extract / 'insts.tsv').write_text('inst\tcell\tx_um\ty_um\n'
                                               'u1\tsky130_fd_sc_hd__inv_1\t0\t0\nu2\tsky130_fd_sc_hd__buf_4\t5\t0\n')
            (extract / 'vdd-grid.sp').write_text('* Sink for u1/VPWR\nI0 p1 0 DC -1e-12\n'
                                                 '* Sink for u2/VPWR\nI1 p2 0 DC -1e-12\n')
            (extract / 'vss-grid.sp').write_text('* Sink for u1/VGND\nI0 g1 0 DC -1e-12\n'
                                                 '* Sink for u2/VGND\nI1 g2 0 DC -1e-12\n')
            maps = ['e1']

            def solve(folder, droop, worst_node, traces=None):
                folder.mkdir()
                window = {'name': 'e1', 'worst_droop_v': max(droop.values()), 'worst_node': worst_node,
                          'worst_time_ps': 1}
                if traces:
                    window['traces_v'] = traces
                (folder / 'solve.json').write_text(json.dumps({'map_windows': maps, 'step_ps': 1, 'windows': [window],
                                                               'node_max_droop_v': droop}))

            solve(root / 'vdd', {'p1': 0.004, 'p2': 0.001}, 'p1')
            solve(root / 'vss', {'g1': 0.002, 'g2': 0.003}, 'g2')
            out = root / 'out'
            step7_squeeze.bound([str(extract), str(root / 'vdd'), str(root / 'vss'), str(out), '--cells', '1'])
            bound = json.loads((out / 'bound.json').read_text())
            self.assertEqual(bound['top'][0]['instance'], 'u1')
            self.assertAlmostEqual(bound['top'][0]['bound_mv'], 6.0)
            self.assertEqual(json.loads((out / 'vss-nodes.json').read_text()), ['g1'])
            # The dip peaks at step 1, the bounce (ground voltage -v) at step 2.
            solve(root / 'vdd-t', {'p1': 0.004}, 'p1', {'p1': [1.8, 1.796, 1.799]})
            solve(root / 'vss-t', {'g1': 0.002}, 'g1', {'g1': [0.0, -0.0005, -0.002]})
            step7_squeeze.squeeze([str(out), str(root / 'vdd-t'), str(root / 'vss-t')])
            worst = json.loads((out / 'squeeze.json').read_text())['worst']
            self.assertAlmostEqual(worst['squeeze_mv'], 4.5, places=9)
            self.assertEqual(worst['time_ps'], 1)
            self.assertLessEqual(worst['squeeze_mv'], worst['bound_mv'])
            # u2 (untraced) is bounded by 1 + 3 = 4 mV, below the traced 4.5 mV: the worst is the chip's.
            report = json.loads((out / 'squeeze.json').read_text())
            self.assertAlmostEqual(report['largest_untraced_bound_mv'], 4.0)
            self.assertTrue(report['worst_is_the_chips'])
            # A node the solver left out (at or below 1 uV) counts at 1 uV: u2 still ranks by its dip.
            solve(root / 'vss-quiet', {'g1': 0.002}, 'g1')
            step7_squeeze.bound([str(extract), str(root / 'vdd'), str(root / 'vss-quiet'), str(root / 'out-quiet')])
            rows = {row['instance']: row for row in json.loads((root / 'out-quiet' / 'bound.json').read_text())['top']}
            self.assertAlmostEqual(rows['u2']['bound_mv'], 1.001)

    # A raw map solve has no map_windows record; its per-node maxima cover its own windows, so
    # the bound records those and squeeze accepts traces of the same windows (estimate 5's driver
    # gave bound the raw map solves).
    def test_bound_from_raw_solves(self):
        import json
        from cpu_droop import step7_squeeze
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            extract = root / 'extract'
            extract.mkdir()
            (extract / 'insts.tsv').write_text('inst\tcell\tx_um\ty_um\nu1\tsky130_fd_sc_hd__inv_1\t0\t0\n')
            (extract / 'vdd-grid.sp').write_text('* Sink for u1/VPWR\nI0 p1 0 DC -1e-12\n')
            (extract / 'vss-grid.sp').write_text('* Sink for u1/VGND\nI0 g1 0 DC -1e-12\n')

            def solve(folder, node, names, traces=None):
                folder.mkdir()
                windows = [dict({'name': name, 'worst_droop_v': 0.001, 'worst_node': node, 'worst_time_ps': 1},
                                **({'traces_v': {node: traces}} if traces else {})) for name in names]
                (folder / 'solve.json').write_text(json.dumps({'step_ps': 1, 'windows': windows,
                                                               'node_max_droop_v': {node: 0.001}}))

            solve(root / 'vdd', 'p1', ['e2', 'e1'])
            solve(root / 'vss', 'g1', ['e1', 'e2'])
            out = root / 'out'
            step7_squeeze.bound([str(extract), str(root / 'vdd'), str(root / 'vss'), str(out)])
            self.assertEqual(json.loads((out / 'bound.json').read_text())['map_windows'], ['e1', 'e2'])
            solve(root / 'vdd-t', 'p1', ['e1', 'e2'], [1.8, 1.799])
            solve(root / 'vss-t', 'g1', ['e1', 'e2'], [0.0, -0.001])
            step7_squeeze.squeeze([str(out), str(root / 'vdd-t'), str(root / 'vss-t')])
            self.assertAlmostEqual(json.loads((out / 'squeeze.json').read_text())['worst']['squeeze_mv'], 2.0)
            # Raw solves of different windows are refused.
            solve(root / 'vss-other', 'g1', ['e1', 'e3'])
            with self.assertRaises(SystemExit):
                step7_squeeze.bound([str(extract), str(root / 'vdd'), str(root / 'vss-other'), str(root / 'out2')])

    # Ground charges: a triangle keeps its own charge, a table event gets its curves' blend.
    def test_ground_charges(self):
        import json
        import numpy as np
        from cell_char import table
        from cpu_droop import step7_squeeze
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            table.write(str(root / 'tables'), [{'key': {'class_key': 'k'}, 'slews_s': [1e-11, 3e-11], 'loads_f': [0.0],
                                                'curves': [[np.array([1e-3, 1e-3])], [np.array([3e-3, 3e-3])]]}],
                        -2e-9, 1e-12, 2, 'vss')
            events = {'rail': 'vss', 'tables': step4_events.tables_identity(str(root / 'tables')),
                      'windows': [{'name': 'e1', 'events': [['g', 0.0, 't', 5e-15, 1e-10, 0, 'inv'],
                                                            ['g', 0.0, 'c', 0, 2e-11, 0.0, 'inv']]}]}
            (root / 'events.json').write_text(json.dumps(events))
            step7_squeeze.charges([str(root / 'events.json'), str(root / 'tables'), str(root / 'charges.json')])
            values = json.loads((root / 'charges.json').read_text())['windows'][0]['charges_c']
            self.assertAlmostEqual(values[0], 5e-15, delta=1e-27)
            self.assertAlmostEqual(values[1], 4e-15, delta=1e-27)
            events['windows'][0]['events'].append(['g', 0.0, 'm', 3, 1e-11, 0.0, 'inv'])
            (root / 'events.json').write_text(json.dumps(events))
            with self.assertRaises(SystemExit):
                step7_squeeze.charges([str(root / 'events.json'), str(root / 'tables'), str(root / 'more.json')])

    # An events file names its table set; another set (a VDD set for ground events) is refused.
    def test_events_name_their_tables(self):
        import numpy as np
        from cell_char import table
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            classes = [{'key': {'class_key': 'k'}, 'slews_s': [1e-11], 'loads_f': [0.0], 'curves': [[np.ones(2)]]}]
            table.write(str(root / 'vdd'), classes, -2e-9, 1e-12, 2)
            table.write(str(root / 'vss'), classes, -2e-9, 1e-12, 2, 'vss')
            events = {'tables': step4_events.tables_identity(str(root / 'vss'))}
            step4_events.check_tables(events, str(root / 'vss'))
            for folder in (str(root / 'vdd'), None):
                with self.assertRaises(SystemExit):
                    step4_events.check_tables(events, folder)
            step4_events.check_tables({}, str(root / 'vdd'))  # files from before step 7 name no set


class ViewerTests(unittest.TestCase):
    # The page carries each cell's worst dip and bounce over every batch, the traced cells' squeeze,
    # and their traces as microvolt samples every 5 ps over the span where they are not quiet.
    def test_page_data(self):
        import base64
        import json
        import re
        import numpy as np
        from cpu_droop import viewer
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            extract, estimate = root / 'extract', root / 'estimate'
            extract.mkdir()
            (extract / 'insts.tsv').write_text('inst\tcell\tx_um\ty_um\nu1\tsky130_fd_sc_hd__buf_12\t10\t20\n'
                                               'u2\tsky130_fd_sc_hd__inv_1\t30\t40\nfill1\tsky130_fd_sc_hd__fill_1\t5\t5\n')
            (extract / 'vdd-grid.sp').write_text('* Sink for u1/VPWR\nI0 p1 0 DC 0\n* Sink for u2/VPWR\nI1 p2 0 DC 0\n')
            (extract / 'vss-grid.sp').write_text('* Sink for u1/VGND\nI0 g1 0 DC 0\n* Sink for u2/VGND\nI1 g2 0 DC 0\n')

            def solve(folder, maxima, windows=('e1',), traces=None, step_ps=1, window_ps=10000):
                (estimate / folder).mkdir(parents=True, exist_ok=True)
                (estimate / folder / 'solve.json').write_text(json.dumps({
                    'step_ps': step_ps, 'window_ps': window_ps,
                    'windows': [{'name': w, 'traces_v': (traces or {}).get(w, {})} for w in windows],
                    'node_max_droop_v': maxima}))
            solve('vdd-batch-0', {'p1': 0.002, 'p2': 0.001}, ('e1',))
            solve('vdd-batch-1', {'p1': 0.003, 'p2': 0.0005}, ('e2',))
            solve('vss-batch-0', {'g1': 0.010, 'g2': 0.0002}, ('e1', 'e2'))
            dip = np.full(10001, 1.8)
            dip[1000:1100] = 1.8 - 0.004  # a 4 mV dip from 1.000 to 1.099 ns
            bounce = np.zeros(10001)
            bounce[1050:1060] = -0.012     # a 12 mV bounce (the ground solve's voltage is minus it)
            solve('vdd-trace', {}, ('e1',), {'e1': {'p1': dip.tolist()}})
            solve('vss-trace', {}, ('e1',), {'e1': {'g1': bounce.tolist()}})
            (estimate / 'squeeze').mkdir()
            (estimate / 'squeeze' / 'bound.json').write_text(json.dumps({
                'worst_dip': {'mv': 3.0}, 'worst_bounce': {'mv': 10.0},
                'top': [{'instance': 'u1', 'vdd_node': 'p1', 'vss_node': 'g1'}]}))
            (estimate / 'squeeze' / 'squeeze.json').write_text(json.dumps({
                'windows': ['e1'], 'largest_untraced_bound_mv': 1.5,
                'worst': {'instance': 'u1', 'cell': 'buf_12', 'squeeze_mv': 16.0},
                'cells': [{'instance': 'u1', 'squeeze_mv': 16.0, 'edge': 'e1', 'time_ps': 1050,
                           'windows': {'e1': {'squeeze_mv': 16.0, 'time_ps': 1050, 'dip_mv_then': 4.0,
                                              'bounce_mv_then': 12.0}}}]}))
            solve('vdd-map-x1', {'p1': 0.004, 'p2': 0.001}, ('e1',))
            solve('vss-map-x1', {'g1': 0.012}, ('e1',))
            page = viewer.build(str(extract), str(estimate), 'T <test>', {'facts': ['f']})
            self.assertIn('<title>T &lt;test></title>', page)
            data = json.loads(re.search(r'const DATA = (\{.*\});\n', page).group(1))
            self.assertEqual(data['edges_total'], 2)
            self.assertEqual(data['cells']['name'], ['u1', 'u2'])  # the fill cell has no grid pins
            self.assertEqual(data['cells']['dip'], [3000, 1000])
            self.assertEqual(data['cells']['bounce'], [10000, 200])
            self.assertEqual(data['cells']['traced'], [0, -1])
            # Over the traced (map) edges; g2 is missing from the ground map, so it counts at the
            # solver's 1 uV floor.
            self.assertEqual(data['cells']['map_bound'], [16000, 1001])
            self.assertEqual(data['traced'][0]['windows']['e1']['dip_then_mv'], 4.0)
            [[edge, first, dip_at, bounce_at, length]] = data['traced'][0]['traces']
            samples = np.frombuffer(base64.b64decode(data['trace_blob']), dtype='<i2')
            self.assertEqual(edge, 0)
            self.assertEqual(first, 1000 // 5 - 1)  # one quiet sample before the dip
            self.assertEqual(samples[dip_at + 1], 4000)
            self.assertEqual(max(samples[bounce_at:bounce_at + length]), 12000)
            self.assertEqual(samples[dip_at + length - 1], 0)
            # The title is escaped before the data goes in.
            self.assertIn('<title>A &amp;B &lt;C</title>', viewer.build(str(extract), str(estimate), 'A &B <C', None))

            def refused(pattern):
                with self.assertRaisesRegex(SystemExit, pattern):
                    viewer.build(str(extract), str(estimate), 'T', None)
            good_trace = {'e1': {'g1': bounce.tolist()}}
            # Refused: a trace solve at 2 ps, an edge twice in one solve, a missing or short trace.
            solve('vss-trace', {}, ('e1',), good_trace, step_ps=2)
            refused('reads 1 ps solves')
            solve('vss-trace', {}, ('e1', 'e1'), good_trace)
            refused('appears twice')
            solve('vss-trace', {}, ('e1',), {'e1': {}})
            refused('no trace on e1')
            solve('vss-trace', {}, ('e1',), {'e1': {'g1': bounce.tolist()[:-1]}})
            refused('samples, not 10001')
            solve('vss-trace', {}, ('e1',), good_trace)
            viewer.build(str(extract), str(estimate), 'T', None)
            # Refused: batches at 2 ps, an edge in two batches, ground batches covering other edges.
            solve('vdd-batch-1', {'p1': 0.003}, ('e2',), step_ps=2)
            refused('reads 1 ps solves')
            solve('vdd-batch-1', {'p1': 0.003}, ('e2',), window_ps=8000)
            refused('window 8000 ps, not 10000 ps')
            solve('vdd-batch-1', {'p1': 0.003}, ('e1', 'e2'))
            refused('more than one vdd batch')
            solve('vdd-batch-1', {'p1': 0.003}, ('e2',))
            solve('vss-batch-0', {'g1': 0.010}, ('e1', 'e3'))
            refused('or other edges')
            solve('vss-batch-0', {'g1': 0.010, 'g2': 0.0002}, ('e1', 'e2'))
            # Refused: traced edges not among the batch edges, a traced cell missing from the bound.
            for folder in ('vdd-batch-0', 'vss-batch-0', 'vdd-batch-1'):
                (estimate / folder / 'solve.json').unlink()
            solve('vdd-batch-0', {'p1': 0.002}, ('e2',))
            solve('vss-batch-0', {'g1': 0.010}, ('e2',))
            refused('not all among the batch edges')
            solve('vdd-batch-0', {'p1': 0.002}, ('e1', 'e2'))
            solve('vss-batch-0', {'g1': 0.010}, ('e1', 'e2'))
            viewer.build(str(extract), str(estimate), 'T', None)
            (estimate / 'squeeze' / 'bound.json').write_text(json.dumps({
                'worst_dip': {'mv': 3.0}, 'worst_bounce': {'mv': 10.0}, 'top': []}))
            refused('not in the squeeze bound')


if __name__ == '__main__':
    unittest.main()
