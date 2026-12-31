"""probe

Expected:
    XXX
"""

from dataclasses import dataclass, field
from enum import Enum


@dataclass
class P:
    x: int = 0


@dataclass
class Box:
    items: list[int] = field(default_factory=list)


class C(Enum):
    R = 1
    G = 2


items: list[int] = []

def _w(v):
    return [v]


def f():
    if not items:
        g = _w(items)
        items.append(1)
        assert g == [[]]
