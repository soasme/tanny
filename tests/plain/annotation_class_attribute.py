"""A Where on a class attribute is its invariant: n is 3 at most, as it holds.

Expected:
    PASS
"""

from typing import Annotated

from temporal_typing import Where

LIMIT = 3


class Counter:
    n: Annotated[int, Where(lambda v: v <= LIMIT)]

    def __init__(self):
        self.n = 1

    def step(self):
        if self.n < 3:
            self.n += 1
