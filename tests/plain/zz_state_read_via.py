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

def _a():
    return _b()

def _b():
    return n


def f():
    global n
    if n < 1:
        n += 1
    assert _a() == 0
