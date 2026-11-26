# Protects CPU droop step 5's characterization tool with synthetic data (no ngspice).

from pathlib import Path
import json
import shutil
import struct
import sys
import tempfile
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from cell_char import deck, raw, run, signal, table  # noqa: E402
from cpu_droop import liberty, step4_events  # noqa: E402

from test_cpu_droop_tools import LIBRARY, load_library  # noqa: E402


def pulse(charge, start, width, base=0.0, span=(-3e-9, 11e-9)):
    """A triangle of `charge` on a constant `base`, as a signal."""
    peak = 2 * charge / width
    t = np.array([span[0], start, start + width / 2, start + width, span[1]])
    return t, np.array([base, base, base + peak, base, base])


class SignalTests(unittest.TestCase):
    # Integrals are exact for straight segments and jumps.
    def test_cumulative_bins_and_steps_keep_charge(self):
        trace = pulse(5e-15, 0.1e-9, 0.2e-9)
        self.assertAlmostEqual(signal.integral(trace, -2e-9, 10e-9), 5e-15, delta=1e-27)
        self.assertAlmostEqual(signal.integral(trace, -2e-9, 0.2e-9), 2.5e-15, delta=1e-27)
        means = signal.bins(trace)
        self.assertEqual(means.size, round(12e-9 / signal.BIN_S))
        self.assertAlmostEqual(means.sum() * signal.BIN_S, 5e-15, delta=1e-27)
        steps = signal.step_signal(means)
        self.assertAlmostEqual(signal.integral(steps, -2e-9, 10e-9), 5e-15, delta=1e-27)
        k = int((0.1001e-9 - signal.START_S) / signal.BIN_S)
        self.assertAlmostEqual(signal.value(steps, [0.1001e-9], 'right')[0], means[k], delta=1e-15)

    # |a - b| is integrated exactly across a sign change.
    def test_absolute_difference_with_crossing(self):
        a = (np.array([0.0, 1.0]), np.array([1.0, -1.0]))
        b = (np.array([0.0, 1.0]), np.array([0.0, 0.0]))
        self.assertAlmostEqual(signal.absolute_difference(a, b, 0.0, 1.0), 0.5, delta=1e-15)

    # The same curve passes with zero error; scaled or late curves fail the right measure.
    def test_compare_finds_charge_and_timing_errors(self):
        reference = pulse(10e-15, 0.0, 0.2e-9, base=1e-9)
        same = signal.compare(reference, reference)
        self.assertEqual(same['worst_ratio'], 0.0)
        self.assertEqual(same['timing_status'], 'eligible')
        bigger = signal.compare(pulse(10.5e-15, 0.0, 0.2e-9, base=1e-9), reference)
        self.assertAlmostEqual(bigger['ratios']['total_energy'], 0.5, delta=1e-6)
        late = signal.compare(pulse(10e-15, 30e-12, 0.2e-9, base=1e-9), reference)
        self.assertAlmostEqual(late['ratios']['timing'], 1.5, delta=1e-6)  # 30 ps against max(20 ps, 11 ps)
        self.assertGreater(late['ratios']['averaged_current'], 1.0)

    # An active reference with a quiet prediction fails timing.
    def test_quiet_prediction_fails_timing(self):
        reference = pulse(10e-15, 0.0, 0.2e-9, base=1e-9)
        quiet = pulse(0.01e-15, 0.0, 0.2e-9, base=1e-9)
        self.assertEqual(signal.compare(quiet, reference)['ratios']['timing'], float('inf'))

    # A reference below the activity floor has no timing; a leakage step can make timing unresolved.
    def test_timing_status(self):
        quiet = pulse(0.01e-15, 0.0, 0.2e-9)
        self.assertEqual(signal.compare(quiet, quiet)['timing_status'], 'quiescent')
        t = np.array([-3e-9, 0.0, 0.0, 0.1e-9, 0.2e-9, 11e-9])
        shifted = (t, np.array([0.0, 0.0, 1e-6, 1e-6 + 2e-6, 1e-6, 1e-6]))
        self.assertEqual(signal.compare(shifted, shifted)['timing_status'], 'unresolved')


class DeckTests(unittest.TestCase):
    PORTS = ['CLK', 'D', 'DE', 'RESET_B', 'VGND', 'VNB', 'VPB', 'VPWR', 'Q']

    # A flip-flop is reset, released, clocked to the wanted bit, then set to the pre-event inputs.
    def test_flip_flop_preparation(self):
        _, cells = load_library()
        flop = cells['dff']
        event = {'cell': 'dff', 'pin': 'CLK', 'edge': 'fall', 'stored': True,
                 'before': {'CLK': True, 'D': False, 'DE': True, 'RESET_B': True}}
        initial, moves = deck.preparation(flop, event)
        self.assertEqual(initial, {'CLK': False, 'D': False, 'DE': False, 'RESET_B': False})
        self.assertEqual(moves[0], ('RESET_B', True))
        self.assertLess(moves.index(('CLK', True)), moves.index(('CLK', False)))
        # The pre-event clock is high, so it rises again only with data that keeps the 1;
        # the data pins then take their pre-event levels.
        self.assertEqual(moves[-2:], [('CLK', True), ('DE', True)])
        self.assertEqual(deck.expected_outputs(flop, event), {'Q': (True, True)})
        rise = dict(event, edge='rise', stored=False, before={'CLK': False, 'D': True, 'DE': True, 'RESET_B': True})
        self.assertEqual(deck.expected_outputs(flop, rise), {'Q': (False, True)})
        impossible = dict(event, before={'CLK': True, 'D': False, 'DE': True, 'RESET_B': False})
        with self.assertRaises(ValueError):
            deck.preparation(flop, impossible)

    # The measured ramp is slew / 0.6 long and centred on the event; loads and ports follow the netlist.
    def test_deck_text(self):
        _, cells = load_library()
        event = {'cell': 'inv', 'pin': 'A', 'edge': 'rise', 'before': {'A': False}, 'stored': None}
        text = deck.deck(cells['inv'], ['A', 'VGND', 'VNB', 'VPB', 'VPWR', 'Y'], ['m.spice', 'inv.spice'],
                         event, 60e-12, 3e-15, 1)
        source = next(line for line in text.splitlines() if line.startswith('V_IN_A'))
        values = [float(x) for x in source[source.index('(') + 1:-1].split()]
        times = values[0::2]
        self.assertAlmostEqual(times[1], deck.ORIGIN_S - 50e-12, delta=1e-21)
        self.assertAlmostEqual(times[2], deck.ORIGIN_S + 50e-12, delta=1e-21)
        self.assertIn('XUUT IN_A VGND VNB VPB VPWR OUT_Y inv', text)
        self.assertIn('C_LOAD_Y OUT_Y 0', text)
        self.assertIn('.tran 1.250000e-13', text)
        self.assertIn('write trace.raw time i(v_vpwr) i(v_vgnd) v(out_y) v(in_a)', text)
        self.assertIn('V_VGND VGND 0 DC 0', text)
        self.assertIn('V_VNB VNB VGND DC 0', text)
        self.assertNotIn('C_LOAD', deck.deck(cells['inv'], ['A', 'VGND', 'VNB', 'VPB', 'VPWR', 'Y'], [], event,
                                              60e-12, 0.0, 0))
        with self.assertRaises(ValueError):
            deck.deck(cells['inv'], ['A', 'VGND', 'VNB', 'VPB', 'VPWR', 'Z'], [], event, 60e-12, 0.0, 0)


class TableTests(unittest.TestCase):
    def test_axes_and_location(self):
        self.assertEqual(table.axis(0.0, 0.0), [0.0])
        even = table.axis(10.0, 20.0)
        self.assertAlmostEqual(even[0], 10.0 / 1.1)
        self.assertAlmostEqual(even[2] - even[1], even[1] - even[0])
        spread = table.axis(1.0, 100.0)
        self.assertAlmostEqual(spread[2] / spread[1], spread[1] / spread[0])
        self.assertEqual(table.locate([1.0, 2.0, 4.0], 4.0), (1, 2, 1.0))
        self.assertIsNone(table.locate([1.0, 2.0], 2.5))
        self.assertIsNone(table.locate([0.0], 1e-18))

    # A grid file gives one count for both axes, or separate slew and load counts.
    def test_class_axes(self):
        entry = {'slew_ns': [0.1, 0.3], 'load_pf': [0.002, 0.08]}
        slews, loads = run.class_axes(entry, 5)
        self.assertEqual((len(slews), len(loads)), (5, 5))
        slews, loads = run.class_axes(entry, [33, 3])
        self.assertEqual((len(slews), len(loads)), (33, 3))
        self.assertAlmostEqual(slews[0], 0.1e-9 / 1.1, delta=1e-24)
        self.assertAlmostEqual(slews[-1], 0.3e-9 * 1.1, delta=1e-24)
        self.assertEqual(run.class_axes({'slew_ns': [0.1, 0.2], 'load_pf': [0.0, 0.0]}, [17, 3])[1], [0.0])

    # Blending is linear, a left-out point is predicted from two steps around it.
    def test_blend_and_left_out(self):
        slews, loads = [1.0, 2.0, 3.0], [0.0]
        curves = [[np.array([s, 2 * s])] for s in slews]
        np.testing.assert_allclose(table.blend(curves, slews, loads, 2.5, 0.0), [2.5, 5.0])
        self.assertEqual(table.left_out(slews, loads), [((1, 0), ((0, 2), (0, 0)))])
        np.testing.assert_allclose(table.predict_left_out(curves, slews, loads, 1, 0, ((0, 2), (0, 0))), [2.0, 4.0])

    # Merged sets keep every class and curve, in order, and refuse duplicates.
    def test_merge_tables(self):
        with tempfile.TemporaryDirectory() as temporary:
            def one(name, key, values, passed=True, left_out=None):
                build = Path(temporary) / name
                build.mkdir()
                folder = build / 'tables'
                table.write(str(folder), [{'key': {'cell': 'c', 'pin': 'A', 'edge': 'rise', 'before': {}, 'stored': None,
                                                   'class_key': key},
                                           'slews_s': [1e-11], 'loads_f': [0.0], 'curves': [[np.array(values)]]}],
                            -2e-9, 1e-12, 2, extra={'left_out': left_out} if left_out else None)
                summary = {'invalid_traces': 0, 'complete_classes': 1, 'classes': 1, 'precision_worst_ratio': 0.0,
                           'precision_limit': 0.1, 'storage_worst_ratio': 0.0, 'storage_limit': 0.1,
                           'grid_density_failures': 0 if passed else 1, 'unresolved_timing': 0}
                (build / 'build-report.json').write_text(json.dumps({'summary': summary}))
                return str(folder)
            a, b = one('a', 'ka', [1.0, 2.0]), one('b', 'kb', [3.0, 4.0])
            failed = one('f', 'kf', [5.0, 6.0], passed=False)
            with self.assertRaises(SystemExit):
                run.merge_tables([str(Path(temporary) / 'm3'), a, failed])
            run.merge_tables([str(Path(temporary) / 'm'), a, b])
            merged = table.read(str(Path(temporary) / 'm'))
            self.assertEqual([c['class_key'] for c in merged['classes']], ['ka', 'kb'])
            self.assertEqual([c['id'] for c in merged['classes']], [0, 1])
            np.testing.assert_array_equal(merged['classes'][1]['curves'][0][0], [3.0, 4.0])
            with self.assertRaises(SystemExit):
                run.merge_tables([str(Path(temporary) / 'm2'), a, a])
            # A set's left-out classes stay left out in the merge, even one another set tables.
            rough = [{'key': 'kb', 'variant': None, 'reason': 'rough outside the narrow grid'}]
            c = one('c', 'kc', [7.0, 8.0], left_out=rough)
            run.merge_tables([str(Path(temporary) / 'm4'), b, c])
            self.assertEqual(table.read(str(Path(temporary) / 'm4'))['left_out'], rough)
            record = json.loads((Path(temporary) / 'm4' / 'merge-record.json').read_text())
            self.assertEqual(record['tabled_and_left_out'], [{'key': 'kb', 'variant': None}])
            # A class left out by two sets is listed once, with each distinct reason.
            d = one('d', 'kd', [9.0, 9.5], left_out=rough)
            run.merge_tables([str(Path(temporary) / 'm5'), c, d])
            self.assertEqual(table.read(str(Path(temporary) / 'm5'))['left_out'], rough)
            e = one('e', 'ke', [1.0, 1.5], left_out=[{'key': 'kb', 'variant': None, 'reason': 'rough outside'}])
            run.merge_tables([str(Path(temporary) / 'm6'), c, e])
            self.assertEqual(table.read(str(Path(temporary) / 'm6'))['left_out'][0]['reason'],
                             'rough outside the narrow grid; rough outside')
            self.assertNotIn('left_out', table.read(str(Path(temporary) / 'm')))

    def test_files_round_trip_and_hash(self):
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary) / 'tables'
            classes = [{'key': {'class_key': 'k'}, 'slews_s': [1e-11, 2e-11], 'loads_f': [0.0],
                        'curves': [[np.array([1.0, 2.0])], [np.array([3.0, 4.0])]]}]
            table.write(str(folder), classes, -2e-9, 1e-12, 2)
            back = table.read(str(folder))
            np.testing.assert_array_equal(back['classes'][0]['curves'][1][0], [3.0, 4.0])
            (folder / 'tables.bin').write_bytes(b'\0' * 32)
            with self.assertRaises(ValueError):
                table.read(str(folder))


class RawTests(unittest.TestCase):
    def test_reads_binary_raw(self):
        header = ('Title: test\nDate: now\nPlotname: Transient Analysis\nFlags: real\nNo. Variables: 2\n'
                  'No. Points: 3\nVariables:\n\t0\ttime\ttime\n\t1\ti(v_vpwr)\tcurrent\nBinary:\n')
        body = struct.pack('<6d', 0.0, -1.0, 1.0, -2.0, 2.0, -3.0)
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / 'trace.raw'
            path.write_bytes(header.encode() + body)
            data = raw.read(str(path))
        np.testing.assert_array_equal(data['time'], [0.0, 1.0, 2.0])
        np.testing.assert_array_equal(data['i(v_vpwr)'], [-1.0, -2.0, -3.0])


def write_raw(path, vectors):
    """A real binary raw file with the given {name: values} (time first)."""
    names = list(vectors)
    points = len(vectors['time'])
    header = (f'Title: test\nPlotname: Transient Analysis\nFlags: real\nNo. Variables: {len(names)}\n'
              f'No. Points: {points}\nVariables:\n'
              + ''.join(f'\t{k}\t{name}\tx\n' for k, name in enumerate(names)) + 'Binary:\n')
    body = np.column_stack([np.asarray(vectors[name], dtype='<f8') for name in names]).tobytes()
    Path(path).write_bytes(header.encode() + body)


def write_job(folder, current, ground=None):
    """One finished job: deck, status and a trace whose output rises from low to high.

    `ground`, when given, is the current sent into VGND (saved as i(v_vgnd), positive).
    """
    folder.mkdir(parents=True)
    (folder / 'deck.cir').write_text(f'* {folder.name}\n')
    (folder / 'status.json').write_text(json.dumps({'returncode': 0, 'timed_out': False, 'trace': True}))
    # Dense samples, as a simulator writes, plus the signal's own corners.
    corners = current[0] if ground is None else np.union1d(current[0], ground[0])
    t = np.union1d(corners, np.arange(current[0][0], current[0][-1], 5e-12))
    drawn = signal.value(current, t, 'right')
    absolute = t + deck.ORIGIN_S
    out = np.where(t < 0.1e-9, 0.0, 1.8)
    vectors = {'time': absolute, 'i(v_vpwr)': -drawn}
    if ground is not None:
        vectors['i(v_vgnd)'] = signal.value(ground, t, 'right')
    vectors['v(out_y)'] = out
    write_raw(folder / 'trace.raw', vectors)


class HeldOutTests(unittest.TestCase):
    # Ratio-spaced axes are drawn by ratio, all draws stay a quarter step from grid values.
    def test_draw_keeps_clear_of_grid_values(self):
        rng = np.random.default_rng(3)
        for axis, space in ((list(np.geomspace(2e-15, 1e-13, 5)), np.log), (list(np.linspace(3e-11, 6e-11, 5)), None)):
            grid = space(np.array(axis)) if space else np.array(axis)
            for _ in range(200):
                x = run.draw(axis, rng)
                v = space(x) if space else x
                k = min(int(np.searchsorted(grid, v, side='right')), len(grid) - 1)
                gap = grid[k] - grid[k - 1]
                self.assertGreaterEqual(min(v - grid[k - 1], grid[k] - v), 0.25 * gap * (1 - 1e-12))
        light = [run.draw(list(np.geomspace(2e-15, 1e-13, 5)), rng) for _ in range(400)]
        self.assertGreater(sum(x < np.geomspace(2e-15, 1e-13, 5)[1] for x in light), 50)  # a quarter in log terms
        self.assertEqual(run.draw([0.0], rng), 0.0)

    # check: pass, fail and invalid points; a failure outweighs an invalid point; frozen decks
    # and simulator are required; a frozen folder is never resumed.
    def test_check_outcomes(self):
        reference = pulse(10e-15, 0.0, 0.2e-9, base=1e-9)
        means = signal.bins(reference)
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary)
            (folder / 'predictions').mkdir()
            points, jobs = [], []
            for number, (scale, fine) in enumerate(((1.0, reference), (2.0, reference),
                                                    (1.0, pulse(20e-15, 0.0, 0.2e-9, base=1e-9)))):
                prediction = folder / 'predictions' / f'h{number:02d}.bin'
                prediction.write_bytes(np.asarray(means * scale, dtype='<f8').tobytes())
                points.append({'point': number, 'class': 0, 'key': 'k', 'slew_s': 5e-11, 'load_f': 0.0,
                               'expected': {'Y': [False, True]}, 'prediction': f'predictions/h{number:02d}.bin',
                               'prediction_sha256': run.sha256(prediction)})
                for level, trace in ((0, reference), (1, fine)):
                    job = folder / 'jobs' / f'h{number:02d}-L{level}'
                    write_job(job, trace)
                    jobs.append({'name': job.name, 'deck_sha256': run.sha256(job / 'deck.cir')})
            identity = {'path_basename': 'ngspice', 'sha256': 'x', 'version': ['ngspice-47']}
            source = folder / 'sources' / 'hd' / 'cell.spice'
            source.parent.mkdir(parents=True)
            source.write_text('* netlist\n')
            (folder / 'contract.json').write_text(json.dumps({'points': points, 'jobs': jobs, 'ngspice': identity,
                                                              'source_files_sha256': {'hd/cell.spice': run.sha256(source),
                                                                                      'liberty': 'not staged'}}))
            (folder / 'ngspice.json').write_text(json.dumps(identity))
            with self.assertRaises(SystemExit):
                run.simulate([str(folder)])
            with self.assertRaises(SystemExit):  # the run never finished
                run.check([str(folder)])
            (folder / 'run.json').write_text(json.dumps({'decks': len(jobs) - 1}))
            with self.assertRaises(SystemExit):  # the run record misses a deck
                run.check([str(folder)])
            (folder / 'run.json').write_text(json.dumps({'decks': len(jobs)}))
            run.check([str(folder)])
            report = json.loads((folder / 'check-report.json').read_text())
            self.assertEqual([p['status'] for p in report['points']], ['pass', 'fail', 'invalid'])
            self.assertEqual(report['outcome'], 'FAIL')
            (folder / 'check-report.json').unlink()
            (folder / 'ngspice.json').write_text(json.dumps(dict(identity, sha256='y')))
            with self.assertRaises(SystemExit):
                run.check([str(folder)])
            (folder / 'ngspice.json').write_text(json.dumps(identity))
            source.write_text('* changed\n')
            with self.assertRaises(SystemExit):
                run.check([str(folder)])
            source.write_text('* netlist\n')
            (folder / 'jobs' / 'h00-L0' / 'deck.cir').write_text('changed\n')
            with self.assertRaises(SystemExit):
                run.check([str(folder)])

    # A frozen folder starts only with the contract's ngspice, and never twice.
    def test_simulate_refuses_other_ngspice_and_restarts(self):
        identity = {'path_basename': 'ngspice', 'sha256': 'x', 'version': ['ngspice-47']}
        real = run.ngspice_identity
        try:
            with tempfile.TemporaryDirectory() as temporary:
                folder = Path(temporary)
                (folder / 'jobs').mkdir()
                (folder / 'contract.json').write_text(json.dumps({'ngspice': identity}))
                run.ngspice_identity = lambda: dict(identity, sha256='other')
                with self.assertRaises(SystemExit):
                    run.simulate([str(folder)])
                self.assertFalse((folder / 'run-started.json').exists())
                (folder / 'run-started.json').write_text('{}')
                run.ngspice_identity = lambda: identity
                with self.assertRaises(SystemExit):
                    run.simulate([str(folder)])
        finally:
            run.ngspice_identity = real


class TableHandOffTests(unittest.TestCase):
    # The event builder reads the class keys and axes that cell_char writes into tables.json.
    def test_event_builder_reads_written_tables(self):
        event = {'cell': 'inv', 'pin': 'A', 'edge': 'rise', 'before': {'A': False}, 'stored': None}
        key = table.class_key(event)
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary) / 'tables'
            table.write(str(folder), [{'key': {**event, 'class_key': key}, 'slews_s': [1e-11, 2e-11],
                                       'loads_f': [0.0], 'curves': [[np.zeros(2)], [np.zeros(2)]]}], -2e-9, 1e-12, 2)
            self.assertEqual(step4_events.read_tables(str(folder)), {key: (0, [1e-11, 2e-11], [0.0])})
        self.assertEqual(key, step4_events.class_key('inv', 'A', 'rise', {'A': False}, None))


class EventTableTests(unittest.TestCase):
    # Step 4 uses a characterized curve for a class in the tables when the slew and load
    # are inside its grid, and the tally counts the rough events by the same class key.
    def test_characterized_events_and_tally(self):
        _, cells = load_library()
        inverter = cells['inv']
        key = step4_events.class_key('inv', 'A', 'rise', {'A': False}, None)
        event = {'cell': 'inv', 'pin': 'A', 'edge': 'rise', 'before': {'A': False}, 'stored': None}
        self.assertEqual(key, table.class_key(event))
        rows = {'A': {'arrival_rise_ns': '0.5', 'arrival_fall_ns': '0.5', 'slew_rise_ns': '0.1', 'slew_fall_ns': '0.1'}}
        variables = {'A': [(0, 'x', '0'), (50000, '0', '1')]}
        counts = step4_events.collections.Counter()
        events = list(step4_events.instance_events('inv', inverter, 'n1', variables, rows.get, {'Y': 0.002}, {}, {},
                                                   counts, tables={key: (3, [5e-11, 2e-10], [1e-15, 3e-15])}))
        self.assertEqual(events[0][1][2:4], ['c', 3])
        self.assertAlmostEqual(events[0][1][4], 1e-10, delta=1e-22)
        self.assertAlmostEqual(events[0][1][5], 2e-15, delta=1e-27)
        tally = {}
        counts = step4_events.collections.Counter()
        events = list(step4_events.instance_events('inv', inverter, 'n1', variables, rows.get, {'Y': 0.002}, {}, {},
                                                   counts, tables={key: (3, [5e-11, 9e-11], [2e-15])}, tally=tally))
        self.assertEqual(events[0][1][2], 't')
        self.assertEqual(counts['characterized class, outside its grid (rough)'], 1)
        self.assertEqual(tally[key]['count'], 1)
        self.assertEqual(json.loads(key)[3], [['A', False]])


class RailTests(unittest.TestCase):
    # VDD is the current drawn from the supply source (sign flipped), VSS the current into ground.
    def test_native_rails(self):
        supply, into_ground = pulse(10e-15, 0.0, 0.2e-9), pulse(4e-15, 0.1e-9, 0.2e-9)
        with tempfile.TemporaryDirectory() as temporary:
            job = Path(temporary) / 'job'
            write_job(job, supply, into_ground)
            (t, vdd), _ = run.native(str(job), 'vdd')
            (_, vss), _ = run.native(str(job), 'vss')
            self.assertAlmostEqual(signal.integral((t, vdd), -3e-9, 11e-9), 10e-15, delta=1e-18)
            self.assertAlmostEqual(signal.integral((t, vss), -3e-9, 11e-9), 4e-15, delta=1e-18)
            self.assertEqual(run.validate(str(job), {'expected': {'Y': [False, True]}}, ('vdd', 'vss')), [])
            old = Path(temporary) / 'old'
            write_job(old, supply)
            with self.assertRaises(ValueError):  # a trace from before step 7 has no ground current
                run.native(str(old), 'vss')

    # A build picks one rail; its tables say which, and merging refuses mixed rails.
    def test_build_rail_and_merge(self):
        supply, into_ground = pulse(10e-15, 0.0, 0.2e-9), pulse(4e-15, 0.1e-9, 0.2e-9)
        with tempfile.TemporaryDirectory() as temporary:
            plan_dir = Path(temporary) / 'plan'
            jobs = []
            for level in (0, 1):
                name = f'c00-s0-l0-L{level}'
                write_job(plan_dir / 'jobs' / name, supply, into_ground)
                jobs.append({'name': name, 'class': 0, 'slew_index': 0, 'load_index': 0, 'level': level,
                             'slew_s': 5e-11, 'load_f': 0.0})
            entry = {'id': 0, 'key': 'k', 'variant': 'accepted range',
                     'event': {'cell': 'inv', 'pin': 'A', 'edge': 'rise', 'before': {'A': False}, 'stored': None},
                     'expected': {'Y': [False, True]}, 'slews_s': [5e-11], 'loads_f': [0.0]}
            (plan_dir / 'plan.json').write_text(json.dumps({'classes': [entry], 'jobs': jobs}))
            builds = {}
            for rail in ('vdd', 'vss'):
                builds[rail] = Path(temporary) / f'build-{rail}'
                run.build([str(plan_dir), str(builds[rail]), '--rail', rail])
                report = json.loads((builds[rail] / 'build-report.json').read_text())
                self.assertEqual(report['rail'], rail)
                self.assertTrue(run.build_passed(report['summary']))
            vss = table.read(str(builds['vss'] / 'tables'))
            self.assertEqual(vss['rail'], 'vss')
            self.assertEqual(vss['classes'][0]['variant'], 'accepted range')
            charge = float(vss['classes'][0]['curves'][0][0].sum() * signal.BIN_S)
            self.assertAlmostEqual(charge, 4e-15, delta=1e-18)
            self.assertEqual(step4_events.read_ground_tables(str(builds['vss'] / 'tables')),
                             {('k', 'accepted range'): (0, [5e-11], [0.0])})
            with self.assertRaises(SystemExit):
                step4_events.read_ground_tables(str(builds['vdd'] / 'tables'))
            with self.assertRaises(SystemExit):
                run.merge_tables([str(Path(temporary) / 'mixed'), str(builds['vdd'] / 'tables'),
                                  str(builds['vss'] / 'tables')])
            with self.assertRaises(SystemExit):
                run.build([str(plan_dir), str(Path(temporary) / 'bad'), '--rail', 'vpb'])

    # A two-rail point passes only when both rails pass; a contract from before step 7 still checks.
    def test_check_two_rails(self):
        supply, into_ground = pulse(10e-15, 0.0, 0.2e-9, base=1e-9), pulse(6e-15, 0.1e-9, 0.2e-9, base=1e-9)
        with tempfile.TemporaryDirectory() as temporary:
            folder = Path(temporary)
            (folder / 'predictions').mkdir()
            points, jobs = [], []
            for number, ground_scale in enumerate((1.0, 2.0)):
                rails = {}
                for rail, signal_in, scale in (('vdd', supply, 1.0), ('vss', into_ground, ground_scale)):
                    path = folder / 'predictions' / f'h{number:02d}-{rail}.bin'
                    path.write_bytes(np.asarray(signal.bins(signal_in) * scale, dtype='<f8').tobytes())
                    rails[rail] = {'prediction': str(path.relative_to(folder)), 'prediction_sha256': run.sha256(path)}
                points.append({'point': number, 'class': 0, 'key': 'k', 'slew_s': 5e-11, 'load_f': 0.0,
                               'expected': {'Y': [False, True]}, 'rails': rails})
                for level in (0, 1):
                    job = folder / 'jobs' / f'h{number:02d}-L{level}'
                    write_job(job, supply, into_ground)
                    jobs.append({'name': job.name, 'deck_sha256': run.sha256(job / 'deck.cir')})
            identity = {'path_basename': 'ngspice', 'sha256': 'x', 'version': ['ngspice-47']}
            (folder / 'contract.json').write_text(json.dumps({'points': points, 'jobs': jobs, 'ngspice': identity}))
            (folder / 'ngspice.json').write_text(json.dumps(identity))
            (folder / 'run.json').write_text(json.dumps({'decks': len(jobs)}))
            run.check([str(folder)])
            report = json.loads((folder / 'check-report.json').read_text())
            self.assertEqual([p['status'] for p in report['points']], ['pass', 'fail'])
            self.assertLessEqual(report['points'][1]['rails']['vdd']['worst_ratio'], 1.0)
            self.assertGreater(report['points'][1]['rails']['vss']['worst_ratio'], 1.0)
            self.assertEqual(report['outcome'], 'FAIL')
        self.assertEqual(run.point_rails({'prediction': 'p', 'prediction_sha256': 's'}),
                         {'vdd': {'prediction': 'p', 'prediction_sha256': 's'}})


class PlanTests(unittest.TestCase):
    # A plan takes classes from its tally, from --also tallies (named cells only) and, unchanged,
    # from earlier plans; a class key may appear twice only with different variants.
    def test_plan_reuse_and_variants(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / 'tiny.lib').write_text(LIBRARY)
            (root / 'models.spice').write_text('* models\n')
            (root / 'inv.spice').write_text('.subckt inv A VGND VNB VPB VPWR Y\n.ends\n')
            sources = {'liberty': {'path': 'tiny.lib', 'sha256': run.sha256(root / 'tiny.lib')},
                       'models': [{'path': 'models.spice', 'stage': 'models.spice',
                                   'sha256': run.sha256(root / 'models.spice')}],
                       'companions': [],
                       'cells': {'inv': {'path': 'inv.spice', 'stage': 'inv.spice', 'sha256': run.sha256(root / 'inv.spice')}}}
            (root / 'sources.json').write_text(json.dumps(sources))
            rise = step4_events.class_key('inv', 'A', 'rise', {'A': False}, None)
            fall = step4_events.class_key('inv', 'A', 'fall', {'A': True}, None)
            entry = {'count': 3, 'charge_c': 1e-15, 'slew_ns': [0.05, 0.1], 'load_pf': [0.0, 0.0]}
            (root / 'rough.json').write_text(json.dumps({rise: entry}))
            (root / 'model.json').write_text(json.dumps({rise: dict(entry, variant='accepted range')}))
            (root / 'other.json').write_text(json.dumps({fall: entry}))
            run.plan([str(root / 'rough.json'), str(root / 'sources.json'), str(root / 'old'), 'inv'])
            old = json.loads((root / 'old' / 'plan.json').read_text())
            run.plan([str(root / 'model.json'), str(root / 'sources.json'), str(root / 'new'), 'inv',
                      '--reuse', str(root / 'old'), '--also', f'{root / "other.json"}:inv'])
            new = json.loads((root / 'new' / 'plan.json').read_text())
            self.assertEqual([(c['key'], c.get('variant')) for c in new['classes']],
                             [(rise, None), (rise, 'accepted range'), (fall, None)])
            self.assertEqual(new['classes'][0]['slews_s'], old['classes'][0]['slews_s'])
            self.assertEqual(new['reused_plans'][0]['classes'], 1)
            self.assertEqual(new['also_tallies'][0]['cells'], ['inv'])
            self.assertTrue((root / 'new' / 'jobs' / 'c02-s0-l0-L0' / 'deck.cir').exists())
            with self.assertRaises(SystemExit):  # the same class twice
                run.plan([str(root / 'rough.json'), str(root / 'sources.json'), str(root / 'twice'), 'inv',
                          '--reuse', str(root / 'old')])
            (root / 'inv.spice').write_text('.subckt inv A VGND VNB VPB VPWR Y\n* changed\n.ends\n')
            sources['cells']['inv']['sha256'] = run.sha256(root / 'inv.spice')
            (root / 'sources.json').write_text(json.dumps(sources))
            with self.assertRaises(SystemExit):  # the reused plan pinned another netlist
                run.plan([str(root / 'model.json'), str(root / 'sources.json'), str(root / 'changed'), 'inv',
                          '--reuse', str(root / 'old')])


def finished_plan(root, rails_currents):
    """A one-class plan (inv input falling, so its output rises as write_job's trace does; five
    slews, zero load) whose jobs all ran, with the given VDD and VSS currents; returns the plan folder."""
    (root / 'tiny.lib').write_text(LIBRARY)
    (root / 'models.spice').write_text('* models\n')
    (root / 'inv.spice').write_text('.subckt inv A VGND VNB VPB VPWR Y\n.ends\n')
    sources = {'liberty': {'path': 'tiny.lib', 'sha256': run.sha256(root / 'tiny.lib')},
               'models': [{'path': 'models.spice', 'stage': 'models.spice', 'sha256': run.sha256(root / 'models.spice')}],
               'companions': [],
               'cells': {'inv': {'path': 'inv.spice', 'stage': 'inv.spice', 'sha256': run.sha256(root / 'inv.spice')}}}
    (root / 'sources.json').write_text(json.dumps(sources))
    key = step4_events.class_key('inv', 'A', 'fall', {'A': True}, None)
    (root / 'tally.json').write_text(json.dumps({key: {'count': 1, 'charge_c': 1e-15, 'slew_ns': [0.05, 0.1],
                                                       'load_pf': [0.0, 0.0]}}))
    run.plan([str(root / 'tally.json'), str(root / 'sources.json'), str(root / 'plan'), 'inv'])
    for job in json.loads((root / 'plan' / 'plan.json').read_text())['jobs']:
        folder = root / 'plan' / 'jobs' / job['name']
        (folder / 'deck.cir').unlink()
        folder.rmdir()
        write_job(folder, *rails_currents)
    (root / 'plan' / 'ngspice.json').write_text(json.dumps({'path_basename': 'ngspice', 'sha256': 'x', 'version': []}))
    return root / 'plan'


class FreezeTests(unittest.TestCase):
    # With a build per rail, every point gets a prediction on each rail; --only limits a rail to the
    # named cells and refuses names with no class; a class left with no rail is refused.
    def test_freeze_two_rails(self):
        currents = (pulse(10e-15, 0.0, 0.2e-9), pulse(4e-15, 0.1e-9, 0.2e-9))
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            plan_dir = finished_plan(root, currents)
            for rail in ('vdd', 'vss'):
                run.build([str(plan_dir), str(root / f'build-{rail}'), '--rail', rail])
            both = f'{root / "build-vdd"},{root / "build-vss"}'
            common = ['--sources', str(root / 'sources.json'), '--seed', '7', '--commit', 'c']
            run.freeze([str(plan_dir), both, str(root / 'h1')] + common)
            contract = json.loads((root / 'h1' / 'contract.json').read_text())
            self.assertEqual(len(contract['points']), 2)
            self.assertEqual(sorted(contract['points'][0]['rails']), ['vdd', 'vss'])
            self.assertEqual(sorted(contract['builds']), ['vdd', 'vss'])
            prediction = np.frombuffer((root / 'h1' / contract['points'][0]['rails']['vss']['prediction']).read_bytes())
            self.assertAlmostEqual(float(prediction.sum() * signal.BIN_S), 4e-15, delta=1e-18)
            self.assertEqual(len(contract['jobs']), 4)
            run.freeze([str(plan_dir), both, str(root / 'h2'), '--only', 'vdd=inv'] + common)
            self.assertEqual(sorted(json.loads((root / 'h2' / 'contract.json').read_text())['points'][0]['rails']),
                             ['vdd', 'vss'])
            with self.assertRaises(SystemExit):  # a misspelt cell must not drop the VDD check quietly
                run.freeze([str(plan_dir), both, str(root / 'h3'), '--only', 'vdd=inv_1'] + common)
            with self.assertRaises(SystemExit):  # the one build's rail limited away from every class
                run.freeze([str(plan_dir), str(root / 'build-vdd'), str(root / 'h4'), '--only', 'vdd=nand'] + common)
            self.assertFalse((root / 'h4').exists())


class LeaveOutAndAdoptTests(unittest.TestCase):
    # A build may leave classes out (named, or every variant); they are neither checked nor tabled,
    # the tables list them, and freeze checks each class on the rails that table it.
    def test_leave_out_and_freeze_by_identity(self):
        currents = (pulse(10e-15, 0.0, 0.2e-9), pulse(4e-15, 0.1e-9, 0.2e-9))
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            plan_dir = finished_plan(root, currents)
            the_plan = json.loads((plan_dir / 'plan.json').read_text())
            key = the_plan['classes'][0]['key']
            (root / 'leave.json').write_text(json.dumps({'classes': [{'key': key, 'variant': None, 'reason': 'small'}]}))
            run.build([str(plan_dir), str(root / 'none'), '--rail', 'vss', '--leave-out', str(root / 'leave.json')])
            report = json.loads((root / 'none' / 'build-report.json').read_text())
            self.assertEqual(report['summary']['classes'], 0)
            self.assertEqual(report['left_out'], [{'key': key, 'variant': None, 'reason': 'small'}])
            self.assertEqual(table.read(str(root / 'none' / 'tables'))['left_out'][0]['reason'], 'small')
            self.assertEqual(step4_events.ground_left_out(str(root / 'none' / 'tables')), {(key, None)})
            (root / 'bad.json').write_text(json.dumps({'classes': [{'key': 'other', 'variant': None, 'reason': 'x'}]}))
            with self.assertRaises(SystemExit):
                run.build([str(plan_dir), str(root / 'bad'), '--leave-out', str(root / 'bad.json')])
            run.build([str(plan_dir), str(root / 'vdd'), '--rail', 'vdd', '--skip-variants'])
            common = ['--sources', str(root / 'sources.json'), '--seed', '7', '--commit', 'c']
            run.freeze([str(plan_dir), f'{root / "vdd"},{root / "none"}', str(root / 'h')] + common)
            contract = json.loads((root / 'h' / 'contract.json').read_text())
            self.assertEqual(sorted(contract['points'][0]['rails']), ['vdd'])
            self.assertEqual(contract['builds']['vss']['left_out'][0]['reason'], 'small')
            run.freeze([str(plan_dir), str(root / 'none'), str(root / 'h0')] + common)
            self.assertEqual(json.loads((root / 'h0' / 'contract.json').read_text())['classes_not_checked'][0]['key'], key)

    # adopt copies the results of byte-identical decks from an earlier plan, and nothing else.
    def test_adopt(self):
        currents = (pulse(10e-15, 0.0, 0.2e-9), pulse(4e-15, 0.1e-9, 0.2e-9))
        with tempfile.TemporaryDirectory() as temporary:
            (Path(temporary) / 'a').mkdir()
            earlier = finished_plan(Path(temporary) / 'a', currents)
            later = Path(temporary) / 'later'
            shutil.copytree(earlier, later)
            jobs = sorted((later / 'jobs').iterdir())
            for folder in jobs:
                for name in ('status.json', 'trace.raw'):
                    (folder / name).unlink()
            (jobs[0] / 'deck.cir').write_text('* a different deck\n')
            (later / 'ngspice.json').unlink()
            run.adopt([str(later), str(earlier)])
            record = json.loads((later / 'adopt-record.json').read_text())
            self.assertEqual(len(record['copied']), len(jobs) - 1)
            self.assertFalse((jobs[0] / 'status.json').exists())
            self.assertTrue((jobs[1] / 'trace.raw').exists())
            self.assertTrue((later / 'ngspice.json').exists())


class SameCurvesTests(unittest.TestCase):
    # The tool check passes only when every shared class has the same axes and curves.
    def test_same_curves(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            def write(name, value):
                table.write(str(root / name), [{'key': {'class_key': 'k'}, 'slews_s': [1e-11], 'loads_f': [0.0],
                                                'curves': [[np.array([value, 1.0])]]},
                                               {'key': {'class_key': 'k', 'variant': 'accepted range'},
                                                'slews_s': [1e-11], 'loads_f': [0.0],
                                                'curves': [[np.array([5.0, 1.0])]]}], -2e-9, 1e-12, 2)
            write('a', 2.0)
            write('b', 2.0)
            write('c', 2.5)
            run.same_curves([str(root / 'a'), str(root / 'b'), str(root / 'ab.json')])
            self.assertTrue(json.loads((root / 'ab.json').read_text())['all_identical'])
            with self.assertRaises(SystemExit):
                run.same_curves([str(root / 'a'), str(root / 'c'), str(root / 'ac.json')])
            self.assertEqual(json.loads((root / 'ac.json').read_text())['classes'][0]['largest_difference_a'], 0.5)


class GroundEventTests(unittest.TestCase):
    # Each event's ground side: a ground curve for an event with a curve on VDD (accepted-model
    # events by their variant), otherwise the rough triangles moved by the load's charge (step 8);
    # the model tally collects accepted-model events.
    def test_ground_events_and_model_tally(self):
        _, cells = load_library()
        inverter = cells['inv']
        key = step4_events.class_key('inv', 'A', 'rise', {'A': False}, None)
        rows = {'A': {'arrival_rise_ns': '0.5', 'arrival_fall_ns': '0.5', 'slew_rise_ns': '0.1', 'slew_fall_ns': '0.1'}}
        variables = {'A': [(0, 'x', '0'), (50000, '0', '1')]}

        def ground(tables):
            return {'tables': tables, 'node': 'g1', 'windows': step4_events.collections.defaultdict(list),
                    'counts': step4_events.collections.Counter()}

        counts = step4_events.collections.Counter()
        g = ground({(key, None): (7, [5e-11, 2e-10], [1e-15, 3e-15])})
        vdd = list(step4_events.instance_events('inv', inverter, 'n1', variables, rows.get, {'Y': 0.002}, {}, {},
                                                counts, tables={key: (3, [5e-11, 2e-10], [1e-15, 3e-15])}, ground=g))
        self.assertEqual(vdd[0][1][2:4], ['c', 3])
        self.assertEqual(g['windows'][vdd[0][0]][0][:4], ['g1', vdd[0][1][1], 'c', 7])
        self.assertEqual(g['windows'][vdd[0][0]][0][4:], vdd[0][1][4:])
        # No ground curve for the class: the ground side is the VDD rough triangle at the ground node,
        # plus the load's charge C*V (the output falls).
        g = ground({})
        rough = list(step4_events.instance_events('inv', inverter, 'n1', variables, rows.get, {'Y': 0.002}, {}, {},
                                                  counts, ground=g))
        [vss] = g['windows'][rough[0][0]]
        self.assertEqual(vss[0], 'g1')
        self.assertEqual(vss[1:3] + vss[4:], rough[0][1][1:3] + rough[0][1][4:])
        self.assertAlmostEqual(vss[3], rough[0][1][3] + 0.002e-12 * 1.8, delta=1e-27)
        # An accepted-model event uses the "accepted range" ground curve and enters the model tally.
        legal = {'inv': {'legal_slew': {'minimum_s': 1e-11, 'maximum_s': 1e-9},
                         'legal_load': {'minimum_f': 0.0, 'maximum_f': 1e-13}}}
        model_events = {('inv', 'a', 'rise', (('a', 'low'),), None): 12}
        g = ground({(key, 'accepted range'): (9, [5e-11, 2e-10], [1e-15, 3e-15]), (key, None): (1, [1.0], [0.0])})
        model_tally = {}
        model = list(step4_events.instance_events('inv', inverter, 'n1', variables, rows.get, {'Y': 0.002}, legal,
                                                  model_events, counts, model_tally=model_tally, ground=g))
        self.assertEqual(model[0][1][2:4], ['m', 12])
        self.assertEqual(g['windows'][model[0][0]][0][2:4], ['c', 9])
        self.assertEqual(model_tally[key]['variant'], 'accepted range')
        self.assertEqual(model_tally[key]['count'], 1)
        self.assertEqual(g['counts']['ground curve'], 1)

    # On VDD, curves made for accepted-model events (a variant) are not used; ground sets are refused.
    def test_vdd_tables_leave_out_variants(self):
        event = {'cell': 'inv', 'pin': 'A', 'edge': 'rise', 'before': {'A': False}, 'stored': None}
        key = table.class_key(event)
        with tempfile.TemporaryDirectory() as temporary:
            classes = [{'key': {**event, 'class_key': key}, 'slews_s': [1e-11], 'loads_f': [0.0], 'curves': [[np.zeros(2)]]},
                       {'key': {**event, 'class_key': key, 'variant': 'accepted range'}, 'slews_s': [2e-11],
                        'loads_f': [0.0], 'curves': [[np.zeros(2)]]}]
            table.write(str(Path(temporary) / 'vdd'), classes, -2e-9, 1e-12, 2)
            table.write(str(Path(temporary) / 'vss'), classes, -2e-9, 1e-12, 2, 'vss')
            self.assertEqual(step4_events.read_tables(str(Path(temporary) / 'vdd')), {key: (0, [1e-11], [0.0])})
            with self.assertRaises(SystemExit):
                step4_events.read_tables(str(Path(temporary) / 'vss'))
            self.assertEqual(len(step4_events.read_ground_tables(str(Path(temporary) / 'vss'))), 2)


if __name__ == '__main__':
    unittest.main()
