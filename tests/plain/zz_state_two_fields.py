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


@dataclass
class Two:
    a: list[int] = field(default_factory=list)
    b: list[int] = field(default_factory=list)

t = Two()

def f():
    if len(t.a) == 0:
        t.a = t.b
        t.a.append(1)
        assert len(t.b) == 0
