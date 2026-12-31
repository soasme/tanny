"""Matching a mutable field out of a NamedTuple inside a for loop shares it.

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
        for _ in range(1):
            match b:
                case (x,):
                    y = x
        b.items.append(2)
        assert len(y) == 1
        done = True
