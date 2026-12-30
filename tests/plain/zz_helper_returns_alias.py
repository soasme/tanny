"""Probe.

Expected:
    PROBE
"""

class Box:
    def __init__(self):
        self.xs: list[int] = []

    def _get(self) -> list[int]:
        return self.xs

    def add(self):
        y = self._get()
        if len(y) < 3:
            y.append(1)
        assert len(self.xs) < 2
