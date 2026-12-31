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


d: dict[str, P] = {"a": P()}

def f():
    match d:
        case {"a": q}:
            q.x = 1
    assert d["a"].x == 0
