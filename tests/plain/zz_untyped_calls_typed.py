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
    return _b(k) + 1

def _b(k: int) -> int:
    return k * 2


def f():
    assert _a(2) == 5
