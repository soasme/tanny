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


@dataclass(frozen=True)
class K:
    a: int = 0
    b: bool = False

seen: set[K] = set()

def f():
    seen.add(K(1))
    seen.add(K(1, False))
    assert len(seen) == 1
