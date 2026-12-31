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


d: dict[str, int] = {"a": 1, "b": 2}

def f():
    match d:
        case {"a": v, **rest}:
            d["b"] = 3
            assert rest == {"b": 2} and v == 1
