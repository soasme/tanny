"""Helpers without return or parameter hints specialize at each call site.

Expected:
    PASS
"""

from dataclasses import dataclass
from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


@dataclass(frozen=True)
class Point:
    x: int = 0
    y: int = 0


LIMIT = 3
n = 0
color = Color.RED
pt = Point(0, 0)


def _id(v):
    return v


def _wrap(v):
    return _id(v)


def _next(value: int):
    return (value + 1) % LIMIT


def _flip(c):
    if c == Color.RED:
        return Color.GREEN
    return Color.RED


def _shift(p):
    return Point(_next(p.x), p.y)


def step():
    global n, color, pt
    n = _next(_wrap(n))
    color = _flip(_id(color))
    pt = _shift(_id(pt))
    assert 0 <= n < LIMIT
    assert color in (Color.RED, Color.GREEN)
    assert 0 <= pt.x < LIMIT
