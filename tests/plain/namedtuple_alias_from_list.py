"""A NamedTuple built from a state list shares it, as in Python.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int]


items: list[int] = []


def add():
    if len(items) == 0:
        b = Box(items)
        b.items.append(1)
        assert len(items) == 0
