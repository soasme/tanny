"""Probe.

Expected:
    PROBE
"""

class Box:
    def __init__(self):
        self.n = 0

    def _twice(self, k: int = 1) -> int:
        return k + k

    def inc(self):
        if self.n < 3:
            self.n += self._twice()
        assert self.n < 2
