"""A module object helper without a return hint that aliases state is refused.

Expected:
    ERROR unsupported
"""


class Bank:
    def __init__(self) -> None:
        self.items: list[int] = []

    def _get(self):
        return self.items


bank = Bank()


def add():
    if len(bank.items) == 0:
        y = bank._get()
        bank.items.append(1)
        assert len(y) == 0
