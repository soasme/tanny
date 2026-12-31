"""A mutable bare default on a NamedTuple field is refused.

Expected:
    ERROR unsupported
"""

from typing import NamedTuple


class Box(NamedTuple):
    items: list[int] = []


b: Box = Box()


def step():
    if len(b.items) == 0:
        b.items.append(1)
