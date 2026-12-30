"""The second call reads a local it never set, an UnboundLocalError. Refused, as
the inlined body would keep the first call's.

Expected:
    ERROR unsupported
"""


class Bank:
    def __init__(self) -> None:
        self.n = 0

    def step(self, first: bool) -> None:
        if first:
            y = 1
        self.n = y


bank = Bank()


def go() -> None:
    for i in range(2):
        bank.step(i == 0)
