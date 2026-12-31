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

def _m(k):
    if k is None:
        return 0
    return k + 1


def f():
    assert _m(None) == 0 and _m(1) == 2
