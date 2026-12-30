"""Probe.

Expected:
    PROBE
"""

class Box:
    def __init__(self):
        self.n = 0

    def _low(self) -> bool:
        return self.n < 1

    def inc(self):
        self.n = 1

    def check(self, x: int):
        assert self._low()
