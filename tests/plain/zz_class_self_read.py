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


class K:
    def __init__(self):
        self.n = 0

    def _get(self):
        return self.n

    def go(self):
        if self._get() < 2:
            self.n += 1
        assert self._get() < 2
