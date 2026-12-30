"""A non-tail call to a method with an early return guard preserves the guard.

Expected:
    PASS
"""

from typing import TYPE_CHECKING


class Bank:
    def __init__(self):
        self.balance = 0

    def deposit(self):
        if self.balance >= 2:
            return
        self.balance += 1


bank = Bank()
calls = 0


def step():
    global calls
    bank.deposit()
    if calls < 2:
        calls += 1


if TYPE_CHECKING:
    from tanny import always

    bounded = always(bank.balance <= 2 and calls <= 2)
