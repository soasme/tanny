"""Ordering comparison on Enum members is ERROR unsupported.

Expected:
    ERROR unsupported
"""

from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


c = Color.RED


def step():
    global c
    assert c < Color.GREEN
