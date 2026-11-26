"""Read ngspice binary raw files (real transient data, little-endian float64)."""

import numpy as np


def read(path):
    """Return {vector name: numpy array} for one real transient raw file."""
    with open(path, 'rb') as handle:
        data = handle.read()
    marker = data.index(b'Binary:\n') + len(b'Binary:\n')
    lines = data[:marker].decode('ascii', 'replace').splitlines()
    header = {}
    for line in lines:
        if ':' in line:
            key, value = line.split(':', 1)
            header.setdefault(key.strip(), value.strip())
    if 'complex' in header.get('Flags', '').lower():
        raise ValueError(f'{path}: complex raw files are not supported')
    count = int(header['No. Variables'])
    points = int(header['No. Points'])
    start = lines.index('Variables:') + 1
    names = [line.split()[1].lower() for line in lines[start:start + count]]
    values = np.frombuffer(data, dtype='<f8', offset=marker)
    if values.size < count * points:
        raise ValueError(f'{path}: {values.size} values, expected {count * points}')
    table = values[:count * points].reshape(points, count)
    return {name: table[:, k].copy() for k, name in enumerate(names)}
