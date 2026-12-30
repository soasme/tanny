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


@dataclass(frozen=True)
class F:
    items: list[int] = field(default_factory=list)


class C:
    def __init__(self):
        self.n = 0

    def check(self):
        assert self.n == 0

c = C(5)

def f():
    c.check()
