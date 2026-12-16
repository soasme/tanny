"""An action a decorator replaces, as Python runs it when it imports the
module: tanny read the def, and passed a body Python never runs (red team,
#14). What runs at import and may change what is declared is refused.

Expected:
    replaced: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


def overdraw(self, amount):
    self.balance -= amount


def replace(f):
    return overdraw


@spec(non_negative=Invariant(lambda s: s.balance >= 0))
@dataclass
class Account:
    balance: State[int] = 0

    def deposit(self, amount: int) -> Annotated[None, Action()]:
        if self.balance < 3:
            self.balance += amount

    @replace
    def withdraw(self, amount: int) -> Annotated[None, Action()]:
        if amount <= self.balance:
            self.balance -= amount


replaced = Model(Account, domains={int: range(1, 3)})
