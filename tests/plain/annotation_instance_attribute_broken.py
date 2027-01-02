"""A Where on an attribute set in __init__ is its invariant: n reaches 3, and it holds 2 at most.

Expected:
    FAIL invariant n
"""

from typing import Annotated

from temporal_typing import Where

LIMIT = 2


class Counter:
    def __init__(self):
        self.n: Annotated[int, Where(lambda v: v <= LIMIT)] = 1

    def step(self):
        if self.n < 3:
            self.n += 1
