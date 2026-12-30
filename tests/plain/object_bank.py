"""A module object with methods, direct field access, and always/prime properties.

Expected:
    PASS
"""

from typing import TYPE_CHECKING, Literal


class Bank:
    LIMIT = 2

    def __init__(self):
        self.balance = 0

    def deposit(self, amount: Literal[1]):
        if self.balance >= self.LIMIT:
            return
        self.balance += amount


bank = Bank()


def put(amount: Literal[1]):
    bank.deposit(amount)


def take():
    if bank.balance == 0:
        return
    bank.balance -= 1


if TYPE_CHECKING:
    from tanny import always, prime

    bounded = always(bank.balance <= bank.LIMIT)
    by_one = always(prime(bank.balance) - bank.balance in (-1, 1))
