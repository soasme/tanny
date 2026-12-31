"""Broken action invariant on a NamedTuple field.

Expected:
    FAIL action-invariant
"""

from typing import TYPE_CHECKING, NamedTuple


class Point(NamedTuple):
    x: int = 0
    y: int = 0


p: Point = Point(0, 0)


def up():
    global p
    if p.x < 2:
        p = Point(p.x + 1, p.y)


def down():
    global p
    if p.x > 0:
        p = Point(p.x - 1, p.y)


if TYPE_CHECKING:
    from tanny import always, prime

    mono = always(prime(p).x >= p.x)
