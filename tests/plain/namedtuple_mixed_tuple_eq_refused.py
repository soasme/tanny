"""A mixed-type NamedTuple is not compared with a tuple: refused, not mis-checked.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Pair(NamedTuple):
    n: int
    s: str


cur: Pair = Pair(0, "a")


def step():
    global cur
    if cur.n < 1:
        assert cur == (0, "a")
        cur = Pair(1, "a")
