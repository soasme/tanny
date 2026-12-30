"""Assigning a field on a frozen @dataclass is refused.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass


@dataclass(frozen=True)
class Point:
    x: int = 0
    y: int = 0


p = Point()


def move():
    p.x = 1
