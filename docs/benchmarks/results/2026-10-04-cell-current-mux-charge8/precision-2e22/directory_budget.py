"""Count live diagnostic storage without failing when temporary files disappear."""
import errno
import os
from pathlib import Path
import stat


def directory_bytes(root):
    def walk_error(error):
        if error.errno != errno.ENOENT:
            raise error

    total = 0
    for directory, _, names in os.walk(root, followlinks=False, onerror=walk_error):
        for name in names:
            try:
                info = (Path(directory) / name).stat()
            except FileNotFoundError:
                continue
            if stat.S_ISREG(info.st_mode):
                total += info.st_size
    return total
