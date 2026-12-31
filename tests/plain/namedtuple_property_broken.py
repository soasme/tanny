"""Broken state invariant on a NamedTuple field.

Expected:
    FAIL invariant
"""

from typing import TYPE_CHECKING, NamedTuple


class Point(NamedTuple):
    x: int = 0
    y: int = 0


p: Point = Point(0, 0)


def dec():
    global p
    if p.x > -1:
        p = Point(p.x - 1, p.y)


if TYPE_CHECKING:
    from tanny import always

    ok = always(p.x >= 0)
