"""Enum members that alias an earlier value are ERROR unsupported.

Expected:
    ERROR unsupported
"""

from enum import Enum


class Color(Enum):
    RED = 1
    CRIMSON = 1


c = Color.RED


def step():
    global c
    c = Color.CRIMSON
