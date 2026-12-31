"""Storing an indexed mutable field from a NamedTuple into a list inside a for loop shares it.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int]


done: bool = False


def go():
    global done
    if not done:
        b = Box([1])
        xs: list[list[int]] = []
        for _ in range(1):
            xs.append(b[0])
        b.items.append(2)
        assert len(xs[0]) == 1
        done = True
