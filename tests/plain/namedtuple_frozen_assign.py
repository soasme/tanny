"""Assigning to a NamedTuple field is refused.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Point(NamedTuple):
    x: int = 0
    y: int = 0


p: Point = Point(0, 0)


def bump():
    p.x = 1
