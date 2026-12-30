"""A predicate that calls a method that changes state is refused.

Expected:
    ERROR unsupported
"""

from typing import TYPE_CHECKING


class Box:
    def __init__(self):
        self.n = 0

    def inc(self):
        self.n = 1


free = 1


def take():
    global free
    free = 0


if TYPE_CHECKING:
    from tanny import always

    held = always(Box().inc() is None)
