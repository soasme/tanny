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

def step():
    if p.x < 2:
        p.x += 1


if TYPE_CHECKING:
    from tanny import always, prime, eventually, leads_to, fair, strong_fair

    fair(step)
    a = leads_to(p == P(1), p == P(2))
