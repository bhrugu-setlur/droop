"""Fake-process checks only; never runs ngspice."""
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
from run import bounded_process


class Bounds(unittest.TestCase):
    def invoke(self, code, timeout=2, budget=5, caps=None, cancelled=False):
        with tempfile.TemporaryDirectory() as directory:
            stop = threading.Event()
            if cancelled:
                stop.set()
            args = {} if caps is None else {'caps': caps}
            return bounded_process([sys.executable, '-c', code], Path(directory), {}, time.monotonic() + budget, stop, timeout=timeout, **args)

    def test_success(self):
        self.assertEqual(self.invoke("print('ok')")['exit_code'], 0)

    def test_child_timeout(self):
        result = self.invoke('import time; time.sleep(5)', timeout=0.1)
        self.assertEqual(result['resource_failure'], 'child timeout')
        self.assertLess(result['seconds'], 3)

    def test_global_budget(self):
        result = self.invoke('import time; time.sleep(5)', budget=0.1)
        self.assertEqual(result['resource_failure'], '30 awake-minute diagnostic budget')

    def test_fast_exit_over_cap(self):
        result = self.invoke("print('x' * 10000)", caps={'stdout.txt': 10})
        self.assertEqual(result['resource_failure'], 'stdout.txt byte cap')

    def test_cancel_before_spawn(self):
        result = self.invoke("raise Exception('must not launch')", cancelled=True)
        self.assertIsNone(result['exit_code'])


if __name__ == '__main__':
    unittest.main()
