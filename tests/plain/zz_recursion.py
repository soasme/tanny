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

def _r(k):
    if k == 0:
        return 0
    return _r(k - 1)


def f():
    assert _r(2) == 0
