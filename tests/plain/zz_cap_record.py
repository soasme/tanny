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

def f():
    if p.x == 0:
        match p:
            case q:
                p.x = 1
                assert q.x == 0
