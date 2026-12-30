"""A mutable bare default on a @dataclass field is refused.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass


@dataclass
class Bag:
    xs: list[int] = []


bag = Bag()


def step():
    bag.xs.append(1)
