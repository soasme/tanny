"""Assigning a helper result into a dataclass field shares the state list.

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


def add():
    if len(items) == 0:
        b = Box()
        b.items = _id(items)
        b.items.append(1)
        assert len(items) == 0
