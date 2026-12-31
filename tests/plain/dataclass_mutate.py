"""Mutating fields and default_factory list field on a @dataclass.

Expected:
    PASS
"""

from dataclasses import dataclass, field
from typing import TYPE_CHECKING


@dataclass
class Box:
    n: int = 0
    xs: list[int] = field(default_factory=list)


box = Box()


def bump():
    if box.n < 2:
        box.n += 1
        box.xs.append(box.n)


if TYPE_CHECKING:
    from tanny import always

    valid = always(box.n <= 2 and len(box.xs) == box.n)
