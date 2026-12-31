"""Basic NamedTuple with attribute access, defaults, equality, sets and dict keys.

Expected:
    PASS
"""

from typing import NamedTuple


class Point(NamedTuple):
    x: int = 0
    y: int = 0


p: Point = Point(0, 0)
seen: set[Point] = set()
counts: dict[Point, int] = {}


def move_x():
    global p
    if p.x < 1:
        q = Point(x=p.x + 1, y=p.y)
        seen.add(q)
        counts[q] = counts.get(q, 0) + 1
        p = q
        assert p.x == 1
        assert p != Point(0, 0)
        assert p in seen
        assert counts[p] == 1


def move_y():
    global p
    if p.y < 1:
        p = Point(p.x, p.y + 1)
        assert p.y == 1
