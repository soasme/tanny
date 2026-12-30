"""Probe.

Expected:
    PROBE
"""

def _add(into: list[int]) -> None:
    into.append(1)


class Box:
    def __init__(self):
        self.xs: list[int] = []

    def add(self):
        if len(self.xs) < 3:
            _add(self.xs)
        assert len(self.xs) < 2
