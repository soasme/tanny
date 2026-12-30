"""probe

Expected:
    XXX
"""

from dataclasses import dataclass, field
from typing import TYPE_CHECKING


@dataclass
class P:
    x: int = 0


@dataclass
class W:
    p: P
    n: int = 0


@dataclass(frozen=True)
class F:
    x: int = 0


@dataclass
class C:
    p: int = 0

    def go(self):
        if self.p < 2:
            self.p += 1

c = C()

def step():
    c.go()


if TYPE_CHECKING:
    from tanny import always, prime

    a = always(prime(c.p) <= c.p)
