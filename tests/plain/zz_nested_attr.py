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


w = W(P())

def step():
    if w.p.x < 2:
        w.p.x += 1


if TYPE_CHECKING:
    from tanny import always, prime, eventually, leads_to, fair, strong_fair

    a = always(prime(w.p).x <= w.p.x)
