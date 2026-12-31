"""Methods on a NamedTuple subclass are refused.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Point(NamedTuple):
    x: int = 0

    def inc(self) -> int:
        return self.x + 1


p: Point = Point(0)


def step():
    global p
    if p.x < 1:
        p = Point(p.inc())
