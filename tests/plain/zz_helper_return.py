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

def g(k: int) -> int:
    match k:
        case 0:
            return 1
        case _:
            return 2

def f():
    assert g(0) == 1 and g(5) == 2
