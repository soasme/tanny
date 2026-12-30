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


items: list[int] = []

def f():
    if len(items) == 0:
        b = Box()
        if len(items) == 0:
            b.items = items
        b.items.append(1)
        assert len(items) == 0
