"""A state invariant over a @dataclass field catches a violation.

Expected:
    FAIL invariant too_far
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
    from tanny import always

    too_far = always(p.x <= 1)
