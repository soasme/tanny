"""What belongs in a predicate stays there; a temporal operand is tested
for truth, as Python tests it.

Expected:
    kept: ERROR unsupported
    truthy: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Property, State, eventually, spec, unchanged


@spec()
@dataclass
class Kept:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        kept = unchanged(self.n)
        self.n += kept


@spec(soon=Property(lambda s: eventually(1)))
@dataclass
class Truthy:
    n: State[int] = 0

    def stay(self) -> Annotated[None, Action()]:
        self.n = self.n


kept = Model(Kept, check_deadlock=False)
truthy = Model(Truthy, check_deadlock=False)
