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

def _d(k):
    return k * 2


def f():
    assert [_d(i) for i in range(3)] == [0, 2, 4]
