"""Value equality for @dataclass instances and inequality across types.

Expected:
    PASS
"""

from dataclasses import dataclass
from typing import TYPE_CHECKING


@dataclass(frozen=True)
class Point:
    x: int
    y: int


@dataclass(frozen=True)
class Other:
    x: int
    y: int


p = Point(0, 0)


def step():
    global p
    assert Point(0, 0) == Point(0, 0)
    assert Point(0, 0) != Point(0, 1)
    assert Point(0, 0) != Other(0, 0)
    assert Point(0, 0) != (0, 0)
    if p == Point(0, 0):
        p = Point(1, 0)


if TYPE_CHECKING:
    from tanny import always

    valid = always(p == Point(0, 0) or p == Point(1, 0))
