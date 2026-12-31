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
    match k:
        case 0:
            return 1
        case 1:
            return 2


def f():
    assert _m(5) is None and _m(0) == 1
