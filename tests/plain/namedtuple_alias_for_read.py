"""Iterating over a fresh local NamedTuple shares its mutable field.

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
        for item in b:
            y = item
        b.items.append(2)
        assert len(y) == 1
        done = True
