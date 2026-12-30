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


f = F()

def step():
    global f
    if f.x < 2:
        f = F(f.x + 1)


if TYPE_CHECKING:
    from tanny import always, prime, eventually, leads_to, fair, strong_fair

    a = always(prime(f).x >= f.x)
