"""A method with a local Enum variable called in a loop is refused so the
first iteration's local does not survive into the second.

Expected:
    ERROR unsupported
"""

from enum import Enum


class Color(Enum):
    RED = 1
    GREEN = 2


class Lamp:
    def __init__(self) -> None:
        self.color = Color.RED

    def step(self, first: bool) -> None:
        if first:
            picked = Color.GREEN
        self.color = picked


lamp = Lamp()


def go() -> None:
    for i in range(2):
        lamp.step(i == 0)
