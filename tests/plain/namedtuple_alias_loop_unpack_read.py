"""Unpacking a mutable field inside a while loop shares it.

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
        y: list[int] = []
        i = 0
        while i < 1:
            (y,) = b
            i += 1
        b.items.append(2)
        assert len(y) == 1
        done = True
