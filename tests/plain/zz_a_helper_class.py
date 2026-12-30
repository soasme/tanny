"""Probe: Python fails.

Expected:
    FAIL
"""

class Box:
    def __init__(self) -> None:
        self.items: list[int] = []

    def _all(self) -> list[int]:
        return self.items

    def go(self) -> None:
        h = self._all()
        if not h:
            h.append(1)
        assert self.items == []
