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


@dataclass
class W:
    p: P = field(default_factory=P)


@dataclass
class G:
    g: list[list[int]] = field(default_factory=list)


p = P()
w = W()

def f():
    w.p = p

def g():
    w.p.x = 1
    assert p.x == 0
