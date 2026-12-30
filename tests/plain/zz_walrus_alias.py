"""Probe.

Expected:
    PROBE
"""

class Box:
    def __init__(self):
        self.xs: list[int] = []

    def add(self):
        if len(y := self.xs) < 3:
            y.append(1)
        assert len(self.xs) < 2
