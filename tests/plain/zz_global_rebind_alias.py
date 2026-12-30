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


a = P()
b = P()

def f():
    global b
    b = a

def g():
    a.x = 1
    assert b.x == 0
