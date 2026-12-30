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
class C:
    xs: list[int] = field(default_factory=list)
    ys: list[int] = field(default_factory=list)

    def go(self):
        if not self.xs:
            self.ys = self.xs
            self.xs.append(1)
            assert not self.ys
