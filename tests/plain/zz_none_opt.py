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


o: int | None = None

def f():
    global o
    match o:
        case None:
            o = 0
        case 0:
            o = 1
        case v:
            assert v == 1
    assert o != 1
