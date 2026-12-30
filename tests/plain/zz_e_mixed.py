"""Probe.

Expected:
    FAIL
"""
from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


c = Color.RED
n = 0


def go() -> None:
    global c, n
    n = 1
    c = Color.RED
    assert c != n or c in (1, 2)
    assert c in {1, 2}
