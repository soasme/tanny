"""A refinement whose initial state the abstract specification does not allow.

Manyan names the violated formula R1!Init, what R1_init stands for.

Expected:
    negative: FAIL refinement init
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Init, Model, Refines, State, spec


@spec(start=Init(lambda s: s.total == 0))
@dataclass
class Tally:
    total: State[int] = 0

    def add(self) -> Annotated[None, Action()]:
        self.total += 1


@spec()
@dataclass
class Votes:
    votes: State[int] = -1

    def vote(self) -> Annotated[None, Action()]:
        if self.votes < 2:
            self.votes += 1

    def refines_tally(self) -> Refines[Tally]:
        return Refines(total=self.votes)


negative = Model(Votes, check_deadlock=False)
