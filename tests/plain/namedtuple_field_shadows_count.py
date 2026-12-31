"""A field named count shadows the tuple method: calling it is refused.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class P(NamedTuple):
    count: int
    index: int


n: int = 0


def step():
    global n
    if n < 1:
        p = P(3, 4)
        assert p.count(3) == 1
        n += 1
