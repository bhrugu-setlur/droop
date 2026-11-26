# Protects focused-test result counting, including successful multiples of ten.

import contextlib
import importlib.machinery
import importlib.util
import io
from pathlib import Path
import sys
import tempfile
import unittest


# Import the executable without invoking its command-line parser.
def load_check():
    path = Path(__file__).resolve().parents[1] / 'tools' / 'check'
    loader = importlib.machinery.SourceFileLoader('droop_check', str(path))
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


check = load_check()


class CheckTests(unittest.TestCase):
    # Use synthetic Cargo output to distinguish zero matches from 10 or 100 passes.
    def test_focused_result_counts(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            for count in (0, 1, 10, 20, 100):
                summary = f'test result: ok. {count} passed; 0 failed; 0 ignored;'
                command = [sys.executable, '-c', f'print({summary!r})']
                with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                    result = check.run_check(command, root, root, count, require_tests=True)
                self.assertEqual(result, 2 if count == 0 else 0)


if __name__ == '__main__':
    unittest.main()
