"""NamedTuple inherits tuple equality and sequence operations.

Expected:
    PASS
"""

from dataclasses import dataclass
from typing import NamedTuple


class Empty(NamedTuple):
    pass


class Point(NamedTuple):
    x: int
    y: int


class Other(NamedTuple):
    a: int
    b: int


@dataclass(frozen=True)
class DataPoint:
    x: int
    y: int


done: bool = False


def check():
    global done
    if not done:
        p = Point(1, 2)
        o = Other(1, 2)
        d = DataPoint(1, 2)
        e = Empty()
        assert p == (1, 2)
        assert p == o
        assert p != [1, 2]
        assert p != d
        assert len(p) == 2
        assert 2 in p
        assert p.index(2) == 1
        assert p.count(1) == 1
        assert p[0:1] == (1,)
        assert p + (3,) == (1, 2, 3)
        assert p * 2 == (1, 2, 1, 2)
        assert not e
        assert p
        assert p == Point(1, 2)
        assert o == (1, 2)
        done = True
