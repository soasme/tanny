"""Comparing distinct Enum types and Enum against int/str follows Python.

Expected:
    PASS
"""

from enum import Enum
from typing import TYPE_CHECKING


class Color(Enum):
    RED = 1
    GREEN = 2


class Mode(Enum):
    ON = 1
    OFF = 2


c: Color | None = Color.RED


def step():
    global c
    assert Color.RED != Mode.ON
    assert Color.RED != 1
    assert Color.RED != "RED"
    assert c != Mode.ON
    c = Color.GREEN if c == Color.RED else Color.RED


if TYPE_CHECKING:
    from tanny import always

    distinct = always(c != Mode.ON and c is not Mode.OFF)
