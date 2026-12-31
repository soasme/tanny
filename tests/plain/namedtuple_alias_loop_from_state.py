"""A NamedTuple built from a state list inside a for loop shares it.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int]


items: list[int] = []


def add():
    if len(items) == 0:
        for _ in range(1):
            b = Box(items)
            b.items.append(1)
        assert len(items) == 0
