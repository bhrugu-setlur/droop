"""Synthetic abnormal-completion checks; never launch native or APFS work."""
import importlib.util
import json
from pathlib import Path
import tempfile
import types
import unittest
from unittest.mock import Mock, patch

PATH = Path(__file__).resolve().parents[1] / 'tools/closed-calibration-capture.py'
SPEC = importlib.util.spec_from_file_location('closed_capture', PATH)
capture = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(capture)


class TerminalChecks(unittest.TestCase):
    def test_old_python_refused_before_capture(self):
        with patch.object(capture.hashlib, 'file_digest', None), self.assertRaises(RuntimeError):
            capture.require_runtime()

    def completion(self, code):
        return {'exit_code': code, 'elapsed_s': 32199.1,
                'wall_clock': 'macOS CLOCK_MONOTONIC_RAW (sleep-inclusive)'}

    def test_signal_kill_without_summary_has_no_verdict(self):
        validate = Mock()
        result = capture.classify_terminal(None, self.completion(-9), validate, {})
        self.assertEqual(result['classification'], 'interrupted_without_scientific_terminal')
        self.assertEqual(result['signal'], 9)
        self.assertIsNone(result['scientific_outcome'])
        self.assertFalse(result['normal_terminal'])
        validate.assert_not_called()

    def test_zero_exit_without_summary_is_not_a_pass(self):
        result = capture.classify_terminal(None, self.completion(0), Mock(), {})
        self.assertFalse(result['normal_terminal'])
        self.assertIsNone(result['scientific_outcome'])

    def test_nonzero_exit_cannot_trust_even_a_candidate_summary(self):
        validate = Mock(return_value='candidate')
        for code in (-9, 2):
            result = capture.classify_terminal(b'{"outcome":"candidate"}', self.completion(code), validate, {})
            self.assertEqual(result['classification'], 'abnormal_exit_with_untrusted_terminal')
            self.assertIsNone(result['scientific_outcome'])
        validate.assert_not_called()

    def test_normal_terminal_requires_existing_validator(self):
        validate = Mock(return_value='candidate')
        data = b'{"outcome":"candidate"}'
        result = capture.classify_terminal(data, self.completion(0), validate, {'review': 'fixed'})
        self.assertTrue(result['normal_terminal'])
        validate.assert_called_once_with(json.loads(data), self.completion(0), {'review': 'fixed'})
        for data, error in [(b'broken', None), (b'{}', AssertionError()), (b'{}', KeyError('missing'))]:
            validate = Mock(side_effect=error) if error else Mock()
            result = capture.classify_terminal(data, self.completion(0), validate, {})
            self.assertEqual(result['classification'], 'untrusted_scientific_terminal')
            self.assertIsNone(result['scientific_outcome'])

    def test_invalid_completion_refused(self):
        for field, value in [('exit_code', True), ('exit_code', '-9'), ('elapsed_s', True),
                             ('elapsed_s', 0), ('elapsed_s', float('nan')),
                             ('wall_clock', 'time.monotonic')]:
            with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                capture.classify_terminal(None, {**self.completion(-9), field: value}, Mock(), {})

    def test_missing_summary_enters_capture_and_preserves_partial_inventories(self):
        # The actual tree-copy primitive is already reviewed. A fake descriptor
        # boundary exercises control flow without APFS, native files or tools.
        with tempfile.TemporaryDirectory() as td:
            root = Path(td).resolve()
            owned = root / 'scratch/cell-current/run'
            native = root / 'scratch/cell-current-native-runs/run'
            operator = root / 'run'
            for path in (owned, native, operator):
                path.mkdir(parents=True)
            class Anchor:
                def __init__(self, path): self.path = path
                def __enter__(self):
                    self.descriptor = __import__('os').open(self.path, __import__('os').O_RDONLY)
                    return self
                def __exit__(self, *args): __import__('os').close(self.descriptor)
                def save(self, name, value):
                    with (self.path / name).open('x') as stream: json.dump(value, stream)
            def regular(path):
                if path.name == 'summary.json': raise FileNotFoundError(path)
                if path.name == 'runner-completion.json': return json.dumps({**self.completion(-9), 'label': 'run'}).encode()
                if path.name == 'manifest.json': return b'{"sources":[]}'
                if path.name == 'calibration-protocol.json': return b'{"helpers":{}}'
                return b'{}'
            def copy_tree(source, destination, prefix, identities):
                # One partial raw file plus an empty call directory is retained.
                name = prefix + '.json'
                destination.save(name, {'partial': True})
                identities[name] = {'sha256': 'fake', 'byte_len': 1}
                return {'files': {'partial': {'sha256': 'fake', 'byte_len': 1}},
                        'directories': ['empty-call']}
            def copy(source, destination, target):
                path = destination.path / target
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b'{}')
                return {'sha256': 'fake', 'byte_len': 2}
            op = types.SimpleNamespace(BUILD=root, LABEL='run', ATTEMPT=operator, HANDOFF=root,
                                       MANIFEST='manifest.json', PROFILE='profile.json', SOURCE=root,
                                       check_binding=Mock(), regular=regular)
            follow = types.SimpleNamespace(op=op, inactive=Mock(), validate_terminal=Mock(),
                        copy_tree=Mock(side_effect=copy_tree),
                        c=types.SimpleNamespace(anchor=types.SimpleNamespace(ArchiveAnchor=Anchor),
                            copy=copy, inventory=lambda a: sorted(str(p.relative_to(a.path))
                                for p in a.path.rglob('*') if p.is_file())))
            destination = root / 'capture'
            result = capture.capture_interrupted(follow, destination)
            self.assertIsNone(result['scientific_outcome'])
            self.assertEqual(follow.copy_tree.call_count, 3)
            retained = json.loads((destination/'original-owned-native-inventories.json').read_bytes())
            self.assertEqual(retained['native']['directories'], ['empty-call'])
            self.assertTrue((destination/'capture-complete.json').is_file())
            follow.validate_terminal.assert_not_called()
            with self.assertRaises(FileExistsError): capture.capture_interrupted(follow, destination)
            with self.assertRaises(ValueError): capture.capture_interrupted(follow, native / 'nested-capture')
            with self.assertRaises(ValueError): capture.capture_interrupted(follow, root)
            follow.inactive.side_effect = AssertionError('external owner')
            with self.assertRaises(AssertionError): capture.capture_interrupted(follow, root / 'active-capture')
            self.assertFalse((root / 'active-capture').exists())


if __name__ == '__main__':
    unittest.main()
