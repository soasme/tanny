"""An Ensures on a method: read on module functions only, so refused.

Expected:
    ERROR unsupported
"""

from typing import Annotated

from temporal_typing import Ensures

LIMIT = 2


class Counter:
    def __init__(self):
        self.n = 0

    def inc(self) -> Annotated[None, Ensures(lambda: True)]:
        self.n = min(self.n + 1, LIMIT)
