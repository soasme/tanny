"""A plain class with a private pure helper method.

Expected:
    PASS
"""

from typing import Literal


class Wallet:
    LIMIT = 3

    def __init__(self):
        self.a = 0
        self.b = 0

    def _total(self, extra: int) -> int:
        return self.a + self.b + extra

    def add_a(self, k: Literal[1, 2]):
        if self._total(k) > self.LIMIT:
            return
        self.a += k
        assert self._total(0) <= self.LIMIT

    def add_b(self, k: Literal[1, 2]):
        if self._total(k) > self.LIMIT:
            return
        self.b += k
        assert self._total(0) <= self.LIMIT
