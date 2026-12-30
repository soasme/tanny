"""A method's keyword-only Enum parameter passed positionally is refused.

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

    def set_color(self, *, c: Color) -> None:
        self.color = c


lamp = Lamp()


def go() -> None:
    lamp.set_color(Color.GREEN)
