"""A class helper's keyword-only parameter passed by position: a TypeError.

Expected:
    ERROR unsupported
"""


class Box:
    def __init__(self) -> None:
        self.n = 0

    def _double(self, *, x: int) -> int:
        return x * 2

    def go(self) -> None:
        if self.n < 3:
            self.n = self._double(1)
