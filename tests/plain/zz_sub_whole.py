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


ps = [P()]

def step():
    if ps[0].x < 2:
        q = ps.pop()
        ps.append(P(q.x + 1))


if TYPE_CHECKING:
    from tanny import always, prime, eventually, leads_to, fair, strong_fair

    a = always(prime(ps)[0].x <= ps[0].x)
