import errno
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from directory_budget import directory_bytes


class DirectoryBudgetTests(unittest.TestCase):
    def test_counts_regular_files_without_following_directory_links(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root/'a').write_bytes(b'abc')
            (root/'sub').mkdir()
            (root/'sub/b').write_bytes(b'12345')
            (root/'loop').symlink_to(root, target_is_directory=True)
            self.assertEqual(directory_bytes(root), 8)

    def test_disappearing_temporary_file_is_not_a_failure(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root/'present').write_bytes(b'123')
            with patch('directory_budget.os.walk', return_value=[(str(root), [], ['present', 'removed'])]):
                self.assertEqual(directory_bytes(root), 3)

    def test_disappearing_temporary_directory_is_not_a_failure(self):
        def walk(root, followlinks, onerror):
            onerror(FileNotFoundError(errno.ENOENT, 'removed during scan'))
            return []
        with patch('directory_budget.os.walk', side_effect=walk):
            self.assertEqual(directory_bytes(Path('/unused')), 0)

    def test_other_walk_errors_remain_failures(self):
        def walk(root, followlinks, onerror):
            onerror(PermissionError(errno.EACCES, 'permission denied'))
            return []
        with patch('directory_budget.os.walk', side_effect=walk):
            with self.assertRaises(PermissionError):
                directory_bytes(Path('/unused'))
