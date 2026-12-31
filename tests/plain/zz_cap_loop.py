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
ps = [P()]

def f():
    for r in range(2):
        q = P()
        match ps:
            case [w]:
                w.x += 1
    assert ps[0].x == 0
