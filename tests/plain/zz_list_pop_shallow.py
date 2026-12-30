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
    ys = list(ps)
    q = ys.pop()
    q.x = 1
    assert ps[0].x == 0
