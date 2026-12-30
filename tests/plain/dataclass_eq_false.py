"""@dataclass(eq=False) is refused because Python compares by identity.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass


@dataclass(eq=False)
class Point:
    x: int = 0


p = Point()


def step():
    global p
    p = Point(1)
