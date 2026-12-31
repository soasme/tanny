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


from typing import TYPE_CHECKING

n = 0

def _ok(k):
    return k < 2


def f():
    global n
    if n < 2:
        n += 1


if TYPE_CHECKING:
    from tanny import always

    a = always(_ok(n))
