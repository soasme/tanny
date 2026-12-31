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


n = 0

def f():
    global n
    t = 0
    for i in range(3):
        match i:
            case 1:
                break
            case _:
                t += 1
    n = t
    assert n == 1
