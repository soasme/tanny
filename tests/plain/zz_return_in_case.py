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
    if n < 3:
        match n:
            case 1:
                return
            case _:
                pass
        n += 1
        assert n < 2
