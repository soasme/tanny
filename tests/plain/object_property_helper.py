"""A property may call a private pure helper on a module object.

Expected:
    PASS
"""

from typing import TYPE_CHECKING


class Bank:
    def __init__(self):
        self.a = 0
        self.b = 0

    def _total(self) -> int:
        return self.a + self.b

    def inc_a(self):
        if self._total() >= 2:
            return
        self.a += 1

    def inc_b(self):
        if self._total() >= 2:
            return
        self.b += 1


bank = Bank()


def step_a():
    bank.inc_a()


def step_b():
    bank.inc_b()


if TYPE_CHECKING:
    from tanny import always

    bounded = always(bank._total() <= 2)
