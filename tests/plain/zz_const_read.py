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


MAX = 2
n = 0

def _m(k):
    return k < MAX


def f():
    assert _m(1) and not _m(2)
