"""A step property with prime(p.x) catches a rising step on a @dataclass.

Expected:
    FAIL action-invariant no_gain
"""

from dataclasses import dataclass
from typing import TYPE_CHECKING


@dataclass
class Point:
    x: int = 0


p = Point()


def step():
    if p.x < 2:
        p.x += 1


if TYPE_CHECKING:
    from tanny import always, prime

    no_gain = always(prime(p.x) <= p.x)
