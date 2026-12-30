"""Probe.

Expected:
    ERROR
"""
from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


seen: set[Color] = set()


def go(x: Color) -> None:
    seen.add(x)
    assert len(sorted(seen)) <= 2
