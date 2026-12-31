"""Unpacking a mutable field out of a state NamedTuple shares it.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int]


box: Box = Box([1])


def go():
    if len(box.items) == 1:
        (y,) = box
        y.append(2)
        assert len(box.items) == 1
