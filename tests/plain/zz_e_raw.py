"""Probe.

Expected:
    FAIL
"""
from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


c = Color.RED


def go() -> None:
    global c
    c = Color.RED
    assert c == 1
