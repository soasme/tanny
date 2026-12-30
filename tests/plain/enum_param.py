"""Enum and Literal[Enum.MEMBER] as action parameter annotations.

Expected:
    PASS
"""

from enum import Enum
from typing import TYPE_CHECKING, Literal


class Color(Enum):
    RED = 1
    GREEN = 2
    BLUE = 3


color = Color.RED


def paint(c: Color):
    global color
    color = c


def signal(c: Literal[Color.RED, Color.GREEN]):
    global color
    color = c


if TYPE_CHECKING:
    from tanny import always

    valid = always(color in (Color.RED, Color.GREEN, Color.BLUE))
