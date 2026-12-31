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


class K:
    Z = 0

p = P()

def f():
    match p:
        case None:
            assert False
        case [x]:
            assert False
        case {"x": _}:
            assert False
        case _:
            assert p.x == 0
