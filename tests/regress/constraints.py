"""A model's constraints, evaluated as TLC evaluates them: on each step.

Expected:
    seen_again: FAIL runtime
    state_failed: FAIL runtime
    overflowed: ERROR unsupported
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, State, prime, spec


# the step 1 -> 0 goes to a state seen: TLC evaluates its constraint all the same
@spec()
@dataclass
class SeenAgain:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = (self.n + 1) % 2


@spec()
@dataclass
class StateFailed:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        self.n = (self.n + 1) % 3


seen_again = Model(SeenAgain, check_deadlock=False, action_constraint=lambda s: (1,).index(s.n + 1) == 0 and prime(s.n) != 7)
state_failed = Model(StateFailed, check_deadlock=False, state_constraint=lambda s: (0, 1).index(s.n) >= 0)
# TLC reports the overflow as an exception there, its message past the first lines
overflowed = Model(SeenAgain, check_deadlock=False, action_constraint=lambda s: prime(s.n) - (2147483647 - s.n) * 2 < 9)
