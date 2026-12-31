"""Reading a mutable field from a state NamedTuple shares it.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int]


box: Box = Box([1])


def go():
    if len(box.items) == 1:
        y = box.items
        y.append(2)
        assert len(box.items) == 1
