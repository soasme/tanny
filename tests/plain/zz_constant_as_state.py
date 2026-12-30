"""Probe.

Expected:
    PROBE
"""

class Box:
    def __init__(self):
        self.n = 0

    LIMIT = 2

    def inc(self):
        LIMIT = self.LIMIT
        if self.n < LIMIT:
            self.n += 1
