"""A method's keyword-only parameter, passed by position: a TypeError in Python.

Expected:
    ERROR unsupported
"""

from typing import Literal


class Bank:
    def __init__(self) -> None:
        self.n = 0

    def put(self, *, x: Literal[1]) -> None:
        if self.n < 3:
            self.n = x


bank = Bank()


def go() -> None:
    bank.put(1)
