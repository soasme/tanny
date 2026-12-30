"""The method reads the module's LIMIT, not its caller's parameter of the name,
so the assert fails. Refused, as the inlined body would read the caller's.

Expected:
    ERROR unsupported
"""


LIMIT = 2


class Bank:
    def __init__(self) -> None:
        self.n = 0

    def add(self) -> None:
        if self.n < LIMIT:
            self.n += 1


bank = Bank()


def go(LIMIT: bool) -> None:
    bank.add()
    assert bank.n < 2
