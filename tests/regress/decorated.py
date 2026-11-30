"""A name of temporal_typing used as a decorator: only @spec is one, and
only of a class. tanny took the file and checked its model.

Expected:
    counted: ERROR misplaced-clause
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@Action(bounded=Invariant(lambda s: s.n <= 2))  # not a decorator
@spec()
@dataclass
class Counted:
    n: State[int] = 0

    def go(self) -> Annotated[None, Action()]:
        if self.n < 2:
            self.n += 1


counted = Model(Counted, check_deadlock=False)
