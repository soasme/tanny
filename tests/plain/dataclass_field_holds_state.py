"""A field set to a list the module holds shares it, as in Python.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass, field


@dataclass
class Box:
    items: list[int] = field(default_factory=list)


items: list[int] = []


def add():
    if len(items) == 0:
        b = Box()
        b.items = items
        b.items.append(1)
        assert len(items) == 0
