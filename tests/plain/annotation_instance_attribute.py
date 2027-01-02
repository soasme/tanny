"""A Where on an attribute set in __init__ is its invariant: n is 3 at most, as it holds.

Expected:
    PASS
"""

from typing import Annotated

from temporal_typing import Where

LIMIT = 3


class Counter:
    def __init__(self):
        self.n: Annotated[int, Where(lambda v: v <= LIMIT)] = 1

    def step(self):
        if self.n < 3:
            self.n += 1
