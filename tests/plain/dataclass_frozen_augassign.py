"""Augmented assignment on a frozen @dataclass field is refused.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass


@dataclass(frozen=True)
class Point:
    x: int = 0


p = Point()


def move():
    p.x += 1
