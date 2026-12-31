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


xs: list[int] = [1, 2]

def f():
    match xs:
        case [_, *rest]:
            xs.append(3)
            assert rest == [2]
