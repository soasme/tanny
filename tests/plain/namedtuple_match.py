"""Sequence match/case patterns on NamedTuple values.

Expected:
    PASS
"""

from typing import NamedTuple


class Triple(NamedTuple):
    tag: str
    x: int
    y: int


t: Triple = Triple("a", 0, 1)
out: int = 0


def step():
    global t, out
    if t.x < 1:
        match t:
            case ("a", 0, y):
                out = y
            case (tag, *rest):
                assert tag == "a"
                assert len(rest) == 2
                out = len(rest)
        match t:
            case ("a", x, y):
                t = Triple("b", x + 1, y)
            case _:
                assert False
