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
log: list[P] = []

def f():
    if len(log) == 0:
        log.append(p)
        p.x = 1
        assert log[0].x == 0
