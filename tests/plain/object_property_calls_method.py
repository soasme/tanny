"""A property calling a state-changing method on a module object is refused.

Expected:
    ERROR unsupported
"""

from typing import TYPE_CHECKING


class Bank:
    def __init__(self):
        self.balance = 0

    def inc(self):
        if self.balance < 2:
            self.balance += 1


bank = Bank()


def step():
    bank.inc()


if TYPE_CHECKING:
    from tanny import always

    held = always(bank.inc() is None)
