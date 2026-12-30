"""Probe.

Expected:
    PROBE
"""

LIMIT = 5


class Box:
    LIMIT = 1

    def __init__(self):
        self.n = 0

    def inc(self):
        if self.n < self.LIMIT:
            self.n += 1
        assert self.n < LIMIT
