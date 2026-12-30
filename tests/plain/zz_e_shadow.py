"""Probe.

Expected:
    ERROR
"""
from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


c = Color.RED


def go(Color: bool) -> None:
    global c
    c = Color.GREEN
