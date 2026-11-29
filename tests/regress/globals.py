"""A module's names, bound once to a value, read in a predicate and a body.

Expected:
    read: FAIL invariant small
    shadowed: ERROR unknown-name
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec

TOP = 3
STEPS = (1, 2)


@spec(small=Invariant(lambda s: s.n < TOP))
@dataclass
class Read:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n < TOP:
            self.n += STEPS[0]


@spec(small=Invariant(lambda s: s.n < 9))
@dataclass
class Shadowed:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = TOP  # TOP is this body's local: Python's UnboundLocalError
        TOP = 1


read = Model(Read, check_deadlock=False)
shadowed = Model(Shadowed, check_deadlock=False)
