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


from typing import Literal

s: Literal["a", "b"] = "a"

def _id(v):
    return v


def f(k: Literal["a", "b"]):
    global s
    s = _id(k)
    assert s == "a"
