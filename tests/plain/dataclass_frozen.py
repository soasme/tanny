"""A frozen @dataclass is immutable and hashable in sets and dicts.

Expected:
    PASS
"""

from dataclasses import dataclass
from typing import TYPE_CHECKING, Literal


@dataclass(frozen=True)
class Point:
    x: int
    y: int


p = Point(0, 0)
seen: set[Point] = set()
counts: dict[Point, int] = {}


def move(dx: Literal[0, 1]):
    global p
    if p.x + dx <= 1:
        p = Point(p.x + dx, p.y)
        seen.add(p)
        counts[p] = 1


if TYPE_CHECKING:
    from tanny import always

    valid = always(p.x <= 1 and len(seen) <= 2)
