"""Heterogeneous NamedTuple constant indexing, unpacking, iteration, and conversion.

Expected:
    PASS
"""

from typing import NamedTuple


class Pair(NamedTuple):
    n: int
    label: str


pair: Pair = Pair(0, "a")


def step():
    global pair
    if pair.n < 1:
        n, s = pair
        assert n == 0
        assert s == "a"
        assert pair[0] + 1 == 1
        assert pair[-1] == "a"
        xs = list(pair)
        assert len(xs) == 2
        assert len(tuple(pair)) == 2
        assert pair[0] == 0
        assert pair[1] == "a"
        count = 0
        for _ in pair:
            count += 1
        assert count == 2
        pair = Pair(pair[0] + 1, "b")
