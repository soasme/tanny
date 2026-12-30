"""Probe.

Expected:
    ERROR
"""
from enum import Enum

c = Color.RED


class Color(Enum):
    RED = 1
    GREEN = 2


def go() -> None:
    global c
    c = Color.GREEN
