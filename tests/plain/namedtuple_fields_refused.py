"""NamedTuple._fields is refused as unsupported.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class P(NamedTuple):
    x: int


p: P = P(0)


def step():
    global p
    if p.x < 1:
        assert len(p._fields) == 1
        p = P(1)
