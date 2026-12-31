"""Shallow copying a fresh local NamedTuple with list() shares its mutable field.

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
        y = list(b)
        b.items.append(2)
        assert len(y[0]) == 1
        done = True
