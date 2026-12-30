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


p = P()

def _bump(q: P):
    q.x += 1

def f():
    if p.x < 2:
        _bump(p)
    assert p.x == 0
