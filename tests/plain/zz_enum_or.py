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


c = C.R

def f():
    global c
    match c:
        case C.R | C.G:
            c = C.G
        case _:
            assert False
    assert c == C.R
