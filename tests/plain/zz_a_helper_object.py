"""Probe: Python fails.

Expected:
    FAIL
"""

class Bank:
    def __init__(self) -> None:
        self.items: list[int] = []
        self.seen = 0

    def _all(self) -> list[int]:
        return self.items


bank = Bank()


def go() -> None:
    h = bank._all()
    if not h:
        h.append(1)
    assert bank.items == []
