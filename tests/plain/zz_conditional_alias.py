"""Probe.

Expected:
    PROBE
"""

class Box:
    def __init__(self):
        self.xs: list[int] = []

    def add(self):
        y = self.xs if True else []
        if len(y) < 3:
            y.append(1)
        assert len(self.xs) < 2
