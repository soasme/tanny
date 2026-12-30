"""A step property with prime(obj.field) catches a rising step.

Expected:
    FAIL action-invariant no_gain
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
    from tanny import always, prime

    no_gain = always(prime(bank.balance) <= bank.balance)
