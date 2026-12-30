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

def keep(q: P) -> P:
    return q

def f():
    r = keep(p)
    r.x = 1
    assert p.x == 0
