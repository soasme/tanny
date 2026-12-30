"""Probe.

Expected:
    FAIL
"""
from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


d: dict[Color, int] = {Color.RED: 0}


def go() -> None:
    d[Color.RED] = 1
    assert d[Color.GREEN] == 0
