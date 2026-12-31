"""NamedTuple with defaults, Optional union, nesting, and Enum field.

Expected:
    PASS
"""

from enum import Enum
from typing import NamedTuple


class Color(Enum):
    RED = 1
    BLUE = 2


class Point(NamedTuple):
    x: int = 0
    y: int = 0
    color: Color = Color.RED


class Line(NamedTuple):
    start: Point = Point()
    end: Point = Point(1, 0, Color.BLUE)


opt: Point | None = None
line: Line = Line()


def set_opt():
    global opt
    if opt is None:
        q = Point(color=Color.BLUE)
        opt = q
        assert q.x == 0
        assert q.y == 0
        assert q.color == Color.BLUE
        assert line.start == Point(0, 0, Color.RED)
        assert line.end.color == Color.BLUE


def clear_opt():
    global opt
    if opt is not None:
        opt = None
