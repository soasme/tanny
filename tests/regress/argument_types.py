"""An argument not of its parameter's declared type, which a type checker
refuses: Python fails only where the value is used (`"a" + 1`), or not
at all (`0 != ""`); TLA⁺ compares no values of two kinds. tanny gave
ERROR internal (fuzz seed 20261219), as with a contract's `Requires`.

Expected:
    read: ERROR unsupported
    contracted: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Ensures, Model, Requires, State, spec


def up(n: int) -> int:
    return n + 1


def count(text: str) -> Annotated[int, Requires(lambda text: text != ""), Ensures(lambda result: 0 <= result <= 2)]:
    return 0 if text == "" else 1


@spec()
@dataclass
class Read:
    n: State[int] = 0
    t: State[str] = "a"

    def go(self) -> Annotated[None, Action()]:
        if self.n >= 2:
            raise ValueError()
        self.n = up(self.t)


@spec()
@dataclass
class Contracted:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n >= 2:
            raise ValueError()
        self.n = count(self.n)


read = Model(Read, check_deadlock=False)
contracted = Model(Contracted, check_deadlock=False)
