"""A property beside classes alone is refused, never dropped.

Expected:
    ERROR
"""

from typing import TYPE_CHECKING


class Box:
    def __init__(self):
        self.n = 0

    def inc(self):
        self.n = 1


if TYPE_CHECKING:
    from tanny import always

    held = always(False)
