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


@dataclass(frozen=True)
class F:
    items: list[int] = field(default_factory=list)


ps = [P()]

def f():
    ys = [q for q in ps]
    ys[0] = P(5)
    for q in ys:
        q.x = 7
    assert ps[0].x == 0
