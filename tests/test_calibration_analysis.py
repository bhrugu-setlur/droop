"""Synthetic checks of the offline cluster-detector replica in tools/calibration-analysis."""
import os
import sys
import unittest

try:
    import numpy as np
except ImportError:  # The replica is optional diagnostics; the Rust checks do not need numpy.
    np = None

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "tools", "calibration-analysis"))


@unittest.skipIf(np is None, "numpy is not installed")
class PrimaryGroupsTest(unittest.TestCase):
    def setUp(self):
        from rawlib import primary_groups

        self.groups = primary_groups
        # 0.25 fs steps around a 10 ns edge, 1 ps steps elsewhere.
        fine = 10e-9 + np.arange(-200, 200) * 0.25e-15
        self.t = np.unique(np.concatenate([np.arange(9e-9, 11e-9, 1e-12), fine]))

    def test_isolated_jump_is_one_narrow_group(self):
        i = np.where(self.t > 10e-9, 50e-6, 0.0)
        groups = self.groups(self.t, i, 2e-9, 18e-9)
        self.assertEqual(len(groups), 1)
        self.assertLessEqual(groups[0][1] - groups[0][0], 1e-15)

    def test_alternating_ringing_is_one_wide_group(self):
        k = np.arange(len(self.t))
        ringing = (self.t > 10e-9) & (self.t < 10e-9 + 20e-15)
        i = np.where(self.t > 10e-9, 50e-6, 0.0) + np.where(ringing, np.where(k % 2, 2.4e-6, -2.4e-6), 0.0)
        groups = self.groups(self.t, i, 2e-9, 18e-9)
        self.assertEqual(len(groups), 1)
        self.assertGreater(groups[0][1] - groups[0][0], 1e-15)

    def test_smooth_ramp_has_no_group(self):
        i = np.clip((self.t - 10e-9) / 1e-12, 0, 1) * 50e-6
        self.assertEqual(self.groups(self.t, i, 2e-9, 18e-9), [])


if __name__ == "__main__":
    unittest.main()
