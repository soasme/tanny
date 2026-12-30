"""A property reading a module object's field catches a violation.

Expected:
    FAIL invariant too_high
"""

from typing import TYPE_CHECKING


class Bank:
    def __init__(self):
        self.balance = 0

    def inc(self):
        if self.balance >= 2:
            return
        self.balance += 1


bank = Bank()


def step():
    bank.inc()


if TYPE_CHECKING:
    from tanny import always

    too_high = always(bank.balance <= 1)
