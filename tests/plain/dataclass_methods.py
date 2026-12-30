"""A method-bearing @dataclass acts as a plain class model.

Expected:
    PASS
"""

from dataclasses import dataclass


@dataclass
class Counter:
    n: int = 0

    def inc(self):
        if self.n < 2:
            self.n += 1
        assert self.n <= 2
