"""A method assigning self.field on a frozen @dataclass is refused.

Expected:
    ERROR unsupported
"""

from dataclasses import dataclass


@dataclass(frozen=True)
class Counter:
    n: int = 0

    def inc(self):
        self.n += 1
