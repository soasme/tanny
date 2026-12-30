"""A data-only @dataclass with defaults and field(default=...).

Expected:
    PASS
"""

from dataclasses import dataclass, field
from typing import TYPE_CHECKING


@dataclass
class Point:
    x: int
    y: int = 0
    tag: str = field(default="a")


p = Point(0)


def step():
    global p
    if p.x < 2:
        p = Point(p.x + 1, y=p.y)


if TYPE_CHECKING:
    from tanny import always

    bounded = always(p.x <= 2 and p.y == 0 and p.tag == "a")
