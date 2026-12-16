"""A Property of no temporal operator: a state predicate of the first
state, with Python's truth, where its value is not a bool. tanny gave
ERROR internal, as Manyan expected a boolean (fuzz seed 20261205). One of
`and` is a conjunction, which Manyan, as TLC, splits off the property and
names by its place: tanny read no clause there and gave ERROR internal
(fuzz seed 20261217).

Expected:
    truthy: PASS
    falsy: FAIL property empty
    both: FAIL property both
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Property, State, spec


@spec(started=Property(lambda s: range(s.x == 0)))
@dataclass
class Truthy:
    x: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.x = 1 - self.x


@spec(empty=Property(lambda s: s.x))
@dataclass
class Falsy:
    x: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.x = 1 - self.x


@spec(both=Property(lambda s: s.x >= 0 and s.x >= 1))
@dataclass
class Both:
    x: State[int] = 0

    def step(self) -> Annotated[None, Action()]:
        self.x = 1 - self.x


truthy = Model(Truthy)
falsy = Model(Falsy)
both = Model(Both)
