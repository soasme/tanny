"""Aliasing a mutable @dataclass state variable and mutating it is refused.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass


@dataclass
class Point:
    x: int = 0


p = Point()


def step():
    q = p
    q.x = 1
