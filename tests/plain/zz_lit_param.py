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


s = "a"

def _id(v):
    return v


def f(k: str = "a"):
    global s
    s = _id(k)
    assert s == "a"
