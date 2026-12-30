"""Probe.

Expected:
    ERROR
"""
from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


c = Color.RED


def go() -> None:
    global c
    Color = 3
    c = Color.GREEN
