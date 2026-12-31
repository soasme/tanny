"""Class and module-object helpers without return or parameter hints work in actions and properties.

Expected:
    PASS
"""

from typing import TYPE_CHECKING


class Bank:
    def __init__(self) -> None:
        self.a = 0
        self.b = 0

    def _sum(self, extra):
        return self.a + self.b + extra

    def inc(self):
        if self._sum(1) <= 2:
            self.a += 1
        assert self._sum(0) <= 2


bank = Bank()


def step():
    if bank._sum(1) <= 2:
        bank.b += 1


if TYPE_CHECKING:
    from tanny import always

    bounded = always(bank._sum(0) <= 2)
