"""Probe: Python fails.

Expected:
    FAIL
"""

class Bank:
    def __init__(self) -> None:
        self.items: list[int] = []
        self.seen = 0

    def note(self, xs: list[int]) -> None:
        if not self.items:
            self.items.append(1)
            self.seen = len(xs)


bank = Bank()


def go() -> None:
    bank.note(bank.items)
    assert bank.seen == 0
