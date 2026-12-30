"""Probe.

Expected:
    PROBE
"""

class Box:
    def __init__(self):
        self.xs: list[int] = []

    def add(self):
        a, b = self.xs, 0
        if len(a) < 3:
            a.append(1)
        assert len(self.xs) < 2
