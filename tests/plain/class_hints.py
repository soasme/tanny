"""A plain class uses class-body hints with list.remove and assigned pop.

Expected:
    PASS
"""

from typing import Literal


class Queue:
    items: list[int]
    last: int | None

    def __init__(self):
        self.items = []
        self.last = None

    def push(self, x: Literal[1, 2]):
        if len(self.items) >= 2:
            return
        self.items.append(x)

    def pop_one(self):
        if not self.items:
            return
        self.last = self.items.pop()

    def drop(self, x: Literal[1, 2]):
        if x not in self.items:
            return
        self.items.remove(x)
        assert len(self.items) <= 2
