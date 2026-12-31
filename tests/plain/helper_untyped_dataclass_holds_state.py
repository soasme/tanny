"""A dataclass constructed inside an untyped helper from state shares that list.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass, field


@dataclass
class Box:
    items: list[int] = field(default_factory=list)


items: list[int] = []


def _make(xs):
    return Box(xs)


def add():
    if len(items) == 0:
        b = _make(items)
        b.items.append(1)
        assert len(items) == 0
