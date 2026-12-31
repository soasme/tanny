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

def _id(v):
    return v


def f():
    assert _id(1) == 1 and _id("a") == "a" and _id(True) is True and _id(1) != _id("1")
