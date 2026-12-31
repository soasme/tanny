"""Mutating a state list held by a local NamedTuple shows through.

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
        items.append(1)
        assert len(b.items) == 0
