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

def f():
    if not items:
        match Box(items):
            case b:
                b.items.append(1)
                assert items == []
