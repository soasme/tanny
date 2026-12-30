"""A plain class with __init__ state, a class constant, and methods.

Expected:
    PASS
"""

from typing import Literal


class Pool:
    LIMIT = 2

    def __init__(self):
        self.free = 2
        self.held: set[str] = set()

    def take(self, who: Literal["a", "b", "c"]):
        if self.free == 0 or who in self.held:
            return
        self.held.add(who)
        self.free -= 1

    def give(self, who: Literal["a", "b", "c"]):
        if who not in self.held:
            return
        self.held.remove(who)
        self.free += 1
        assert self.free <= self.LIMIT
