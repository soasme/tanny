"""Probe.

Expected:
    PROBE
"""

class Box:
    LIMIT = 2

    def __init__(self):
        self.n = 0

    def inc(self):
        if self.n < LIMIT:
            self.n += 1
