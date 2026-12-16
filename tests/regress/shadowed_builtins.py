"""A builtin's name bound again, by the module or a body: Python calls
what it is bound to. tanny called the builtin, and passed a floor at 0
that Python's max, the module's own, never takes (red team, #14).

Expected:
    module_def: FAIL invariant non_negative
    unannotated: ERROR unsupported
    local: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


def max(a: int, b: int) -> int:
    return b


def min(a, b):
    return b


@spec(non_negative=Invariant(lambda s: s.balance >= 0))
@dataclass
class ModuleDef:
    balance: State[int] = 1

    def withdraw(self) -> Annotated[None, Action()]:
        if self.balance > -2:
            self.balance = max(0, self.balance - 2)


@spec(non_negative=Invariant(lambda s: s.balance >= 0))
@dataclass
class Unannotated:
    balance: State[int] = 1

    def withdraw(self) -> Annotated[None, Action()]:
        if self.balance > -2:
            self.balance = -min(0, 2 - self.balance)


@spec(non_negative=Invariant(lambda s: s.balance >= 0))
@dataclass
class Local:
    balance: State[int] = 1

    def withdraw(self) -> Annotated[None, Action()]:
        abs = 0
        if self.balance > abs:
            self.balance = abs(self.balance - 2)


module_def = Model(ModuleDef, check_deadlock=False)
unannotated = Model(Unannotated, check_deadlock=False)
local = Model(Local, check_deadlock=False)
