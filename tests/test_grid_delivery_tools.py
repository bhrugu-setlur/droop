# Protects the grid-delivery deck builder and reference reader without running ngspice.

import contextlib
import hashlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import struct
import sys
import tempfile
import unittest
import unittest.mock


# Import an executable tool without running its command line.
def load(name):
    path = Path(__file__).resolve().parents[1] / 'tools' / name
    loader = importlib.machinery.SourceFileLoader(name.replace('-', '_'), str(path))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


deck = load('grid-delivery-deck')
reference = load('grid-delivery-reference')

# A staircase like the model's curves: 1 mA, a jump to 3 mA at 1 ps, a jump to 0 at 4 ps.
STAIRCASE = [[-1e-12, 1e-3], [1e-12, 1e-3], [1e-12, 3e-3], [4e-12, 3e-3], [4e-12, 0.0], [20e-12, 0.0]]

SPEC = {
    'format': 'droop-grid-delivery-spec-v1',
    'name': 'tiny',
    'grid': {'rows': 2, 'cols': 2, 'vdd_v': 1.8, 'r_segment_ohm': 3.0, 'r_strap_ohm': 1.0,
             'strap_row': 0, 'c_node_f': 1e-12},
    'time': {'stop_s': 10e-12, 'output_step_s': 1e-12, 'reference_max_step_s': 2e-14},
    'sources': [{'case': 'case-0000.json', 'row': 1, 'col': 0, 'start_s': 2e-12}],
}


def write_predictions(root, points):
    data = json.dumps({'case_id': {'event': 3}, 'points': points}).encode()
    (root / 'case-0000.json').write_bytes(data)
    entry = {'path': 'case-0000.json', 'byte_len': len(data), 'sha256': hashlib.sha256(data).hexdigest()}
    (root / 'index.json').write_text(json.dumps({'model_sha256': 'model', 'predictions': [entry]}))


# Stands in for ngspice: writes a binary raw for the deck in its folder, with points every half
# output step. In the half-step run (maximum step under 1.5e-14 s) FAKE_HALF_STEP_MODE changes:
# 'all' every value by 2 uV; 'sample' the on-grid point at 1 ps by 2 uV (minimum unchanged);
# 'minimum' the off-grid point at 3.5 ps by -1 mV, making it the new minimum (grid unchanged).
FAKE_NGSPICE = '''#!{python}
import os, struct, sys
if sys.argv[1:] == ['--version']:
    print('** ngspice-47 : fake')
    sys.exit(0)
lines = open('deck.cir').read().splitlines()
tran = [line for line in lines if line.startswith('.tran ')][0].split()
step, stop, maximum = float(tran[1]), float(tran[2]), float(tran[4])
write = [line for line in lines if line.startswith('write reference.raw ')][0].split()[2:]
mode = os.environ['FAKE_HALF_STEP_MODE'] if maximum < 1.5e-14 else 'none'
def change(k):
    return {{'all': 2e-6, 'sample': 2e-6 if k == 2 else 0.0, 'minimum': -1e-3 if k == 7 else 0.0}}.get(mode, 0.0)
times = [k * step / 2 for k in range(round(2 * stop / step) + 1)]
values = [v for k, t in enumerate(times)
          for v in [t] + [1.8 - 1e-3 * (j + 1) * t / stop + change(k) for j in range(len(write))]]
header = ['Title: fake', 'Date: today', 'Plotname: Transient Analysis', 'Flags: real',
          'No. Variables: %d' % (len(write) + 1), 'No. Points: %d' % len(times), 'Variables:']
header += ['\\t%d\\t%s\\tx' % (k, name) for k, name in enumerate(['time'] + write)]
with open('reference.raw', 'wb') as handle:
    handle.write(('\\n'.join(header) + '\\nBinary:\\n').encode() + struct.pack('<%dd' % len(values), *values))
'''


def raw_file(nodes, rows):
    names = ['time'] + [f'v({node})' for node in nodes]
    header = ['Title: test', 'Date: today', 'Plotname: Transient Analysis', 'Flags: real',
              f'No. Variables: {len(names)}', f'No. Points: {len(rows)}', 'Variables:']
    header += [f'\t{k}\t{name}\t{"time" if k == 0 else "voltage"}' for k, name in enumerate(names)]
    values = [value for row in rows for value in row]
    return ('\n'.join(header) + '\nBinary:\n').encode() + struct.pack(f'<{len(values)}d', *values)


class DeckTests(unittest.TestCase):
    # Jumps become 1 fs ramps and the window ends get interpolated points.
    def test_jumps_are_spread_and_the_curve_is_clipped(self):
        points, jumps = deck.source_points({'points': STAIRCASE}, 2e-12, 10e-12)
        self.assertEqual(jumps, 2)
        expected = [(0.0, 1e-3), (1e-12, 1e-3), (3e-12, 1e-3), (3.001e-12, 3e-3),
                    (6e-12, 3e-3), (6.001e-12, 0.0), (10e-12, 0.0)]
        self.assertEqual(len(points), len(expected))
        for (t, i), (want_t, want_i) in zip(points, expected):
            self.assertAlmostEqual(t, want_t, delta=1e-24)
            self.assertAlmostEqual(i, want_i, delta=1e-18)
        self.assertTrue(all(b[0] > a[0] for a, b in zip(points, points[1:])))

    # The deck has the mesh, a PWL source and the reference commands.
    def test_deck_lists_the_mesh_source_and_reference_commands(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            write_predictions(root, STAIRCASE)
            spec_path = root / 'spec.json'
            spec_path.write_text(json.dumps(SPEC))
            out = root / 'deck.cir'
            with contextlib.redirect_stdout(io.StringIO()):
                deck.main(['deck', str(spec_path), str(root), str(out)])
            text = out.read_text()
            self.assertEqual(text.count('\nRstrap'), 2)
            self.assertEqual(text.count('\nRh'), 2)
            self.assertEqual(text.count('\nRv'), 2)
            self.assertEqual(text.count('\nC'), 4)
            self.assertIn('\nIcell0 n1_0 0 PWL(0.0 0.001\n+ ', text)
            self.assertIn('\n.tran 1e-12 1e-11 0 2e-14\n', text)
            self.assertIn('\nwrite reference.raw v(n0_0) v(n0_1) v(n1_0) v(n1_1)\n', text)
            with self.assertRaises(FileExistsError), contextlib.redirect_stdout(io.StringIO()):
                deck.main(['deck', str(spec_path), str(root), str(out)])

    # A prediction that does not match its index entry is refused.
    def test_changed_prediction_is_refused(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            write_predictions(root, STAIRCASE)
            (root / 'case-0000.json').write_text('{"points": []}')
            with self.assertRaises(SystemExit):
                deck.load_predictions(str(root), ['case-0000.json'])


class ReferenceTests(unittest.TestCase):
    # Minimums come from computed points; samples are interpolated onto the grid.
    def test_raw_points_give_minimums_and_grid_samples(self):
        rows = [(0.0, 1.8, 1.8), (0.5e-12, 1.7, 1.79), (1.5e-12, 1.75, 1.6), (2e-12, 1.8, 1.7)]
        nodes, count = reference.summarize(raw_file(['a', 'b'], rows), ['a', 'b'], 1e-12, 2e-12)
        self.assertEqual(count, 4)
        self.assertEqual((nodes[0]['minimum_v'], nodes[0]['minimum_time_s']), (1.7, 0.5e-12))
        self.assertEqual((nodes[1]['minimum_v'], nodes[1]['minimum_time_s']), (1.6, 1.5e-12))
        self.assertAlmostEqual(nodes[0]['samples_v'][1], 1.725, delta=1e-12)
        self.assertAlmostEqual(nodes[1]['samples_v'][1], 1.695, delta=1e-12)
        self.assertEqual(nodes[0]['samples_v'][2], 1.8)

    # Raw variables must be exactly the deck's node voltages.
    def test_raw_with_other_variables_is_refused(self):
        rows = [(0.0, 1.8), (1e-12, 1.7)]
        with self.assertRaises(SystemExit):
            reference.read_raw(raw_file(['other'], rows), ['a'])

    # A fake ngspice exercises both runs and the 1 uV agreement rule end to end.
    def test_half_step_run_decides_validity(self):
        deck_text = ('V1 a 0 1.8\n.tran 1e-12 4e-12 0 2e-14\n.control\nset filetype=binary\nrun\n'
                     'write reference.raw v(a) v(b)\n.endc\n.end\n')
        for mode, valid in (('none', True), ('all', False), ('sample', False), ('minimum', False)):
            with tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                fake = root / 'bin' / 'ngspice'
                fake.parent.mkdir()
                fake.write_text(FAKE_NGSPICE.format(python=sys.executable))
                fake.chmod(0o755)
                deck_path = root / 'deck.cir'
                deck_path.write_text(deck_text)
                out, raw_dir = root / 'reference.json', root / 'raw'
                environment = {'PATH': f'{fake.parent}{os.pathsep}{os.environ["PATH"]}',
                               'FAKE_HALF_STEP_MODE': mode}
                with unittest.mock.patch.dict(os.environ, environment), \
                        contextlib.redirect_stdout(io.StringIO()):
                    reference.main(['reference', str(deck_path), str(out), str(raw_dir)])
                result = json.loads(out.read_text())
                agreement = result['agreement']
                self.assertEqual(agreement['valid'], valid, mode)
                self.assertEqual(agreement['max_minimum_difference_v'] > 1e-6, mode in ('all', 'minimum'), mode)
                self.assertEqual(agreement['max_sample_difference_v'] > 1e-6, mode in ('all', 'sample'), mode)
                self.assertEqual(result['settings']['check_maximum_step_s'], 1e-14)
                self.assertEqual([node['node'] for node in result['nodes']], ['a', 'b'])
                self.assertEqual(len(result['nodes'][0]['samples_v']), 5)
                self.assertTrue((raw_dir / 'main' / 'reference.raw').is_file())
                self.assertTrue((raw_dir / 'half-step' / 'reference.raw').is_file())

    # The .tran line and the write command define the run.
    def test_deck_settings_read_the_tran_and_write_lines(self):
        text = 'V1 a 0 1\n.tran 1e-12 3e-09 0 2e-14\n.control\nwrite reference.raw v(n0_0) v(n1_2)\n.endc\n'
        line, step, stop, maximum, nodes = reference.deck_settings(text)
        self.assertEqual((step, stop, maximum, nodes), (1e-12, 3e-9, 2e-14, ['n0_0', 'n1_2']))
        self.assertEqual(line, '.tran 1e-12 3e-09 0 2e-14')


if __name__ == '__main__':
    unittest.main()
