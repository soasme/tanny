"""Probe.

Expected:
    PROBE
"""

class Box:
    def __init__(self):
        self.g: list[list[int]] = [[]]

    def add(self):
        for row in self.g:
            if len(row) < 3:
                row.append(1)
        assert len(self.g[0]) < 2
