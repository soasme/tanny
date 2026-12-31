"""Liveness property over a NamedTuple state variable with fairness.

Expected:
    PASS
"""

from typing import TYPE_CHECKING, NamedTuple


class Point(NamedTuple):
    x: int = 0


p: Point = Point(0)


def inc():
    global p
    if p.x < 2:
        p = Point(p.x + 1)


if TYPE_CHECKING:
    from tanny import eventually, fair

    fair(inc)
    reaches_two = eventually(p.x == 2)
