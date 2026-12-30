"""Probe: Python fails.

Expected:
    FAIL
"""

class Bank:
    def __init__(self) -> None:
        self.items: list[int] = []
        self.seen = 0

    def add(self) -> None:
        h = self.items
        if not h:
            h.append(1)
        assert self.items == []


bank = Bank()


def go() -> None:
    bank.add()
