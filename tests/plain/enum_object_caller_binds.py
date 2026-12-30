"""An inlined method reads the module's Enum Color, not its caller's parameter
of the same name. Refused, as the inlined body would read the caller's.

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

    def paint(self) -> None:
        self.color = Color.GREEN


lamp = Lamp()


def go(Color: bool) -> None:
    lamp.paint()
    assert lamp.color == lamp.color
