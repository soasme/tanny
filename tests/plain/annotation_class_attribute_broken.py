"""A Where on a class attribute is its invariant: n reaches 3, and it holds 2 at most.

Expected:
    FAIL invariant n
"""

from typing import Annotated

from temporal_typing import Where

LIMIT = 2


class Counter:
    n: Annotated[int, Where(lambda v: v <= LIMIT)]

    def __init__(self):
        self.n = 1

    def step(self):
        if self.n < 3:
            self.n += 1
