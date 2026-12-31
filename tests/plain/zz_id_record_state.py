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


p = P()
r = P(5)

def _id(v):
    return v


def f():
    global r
    if p.x == 0:
        r = _id(p)
        p.x = 1
        assert r.x == 0
