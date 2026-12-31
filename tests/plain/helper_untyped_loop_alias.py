"""Aliasing state or a local through an untyped helper inside a loop.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass, field


@dataclass
class Box:
    items: list[int] = field(default_factory=list)


items: list[int] = []


def _id(xs):
    return xs


def step():
    if len(items) == 0:
        xs = [1]
        b = Box()
        for _ in [0]:
            y = _id(xs)
            xs.append(2)
            assert len(y) == 1
            b.items = _id(items)
            b.items.append(1)
            assert len(items) == 0
