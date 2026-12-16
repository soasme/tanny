"""A refinement whose initial state the abstract specification does not allow.

An abstract initial state of two variables is a conjunction, which Manyan,
as TLC, splits off the property and names by its place: tanny read no
clause there and gave ERROR internal (fuzz seed 20261217).

Expected:
    negative: FAIL refinement init
    two_negative: FAIL refinement init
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


@spec()
@dataclass
class Pair:
    total: State[int] = 0
    rounds: State[int] = 0

    def add(self) -> Annotated[None, Action()]:
        self.total += 1


@spec()
@dataclass
class TwoVotes:
    votes: State[int] = -1

    def vote(self) -> Annotated[None, Action()]:
        if self.votes < 2:
            self.votes += 1

    def refines_pair(self) -> Refines[Pair]:
        return Refines(total=self.votes, rounds=0)


negative = Model(Votes, check_deadlock=False)
two_negative = Model(TwoVotes, check_deadlock=False)
