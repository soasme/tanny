"""Probe: Python fails.

Expected:
    FAIL
"""

class Bank:
    def __init__(self) -> None:
        self.items: list[int] = []
        self.seen = 0

    def fill(self, xs: list[int]) -> None:
        xs.append(1)


bank = Bank()


def go() -> None:
    ys: list[int] = []
    bank.fill(ys)
    assert ys == []
