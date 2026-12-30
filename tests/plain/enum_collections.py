"""Enum members inside sets, dicts, and optional state.

Expected:
    PASS
"""

from enum import Enum
from typing import TYPE_CHECKING


class Color(Enum):
    RED = 1
    GREEN = 2


seen: set[Color] = set()
counts: dict[Color, int] = {}
current: Color | None = None


def visit(c: Color):
    global current
    current = c
    seen.add(c)
    counts[c] = 1


if TYPE_CHECKING:
    from tanny import always

    bounded = always(len(seen) <= 2 and (current is None or current in (Color.RED, Color.GREEN)))
