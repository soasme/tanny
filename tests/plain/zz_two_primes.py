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


p = P()
r = P()

def step():
    global p, r
    if p.x < 2:
        p.x += 1


if TYPE_CHECKING:
    from tanny import always, prime, eventually, leads_to, fair, strong_fair

    a = always(prime(p.x) == prime(r.x))
