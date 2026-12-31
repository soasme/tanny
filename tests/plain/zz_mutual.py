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

def _a(k):
    return 0 if k == 0 else _b(k - 1)

def _b(k):
    return _a(k)


def f():
    assert _a(2) == 0
