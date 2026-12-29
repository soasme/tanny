"""A state variable that is a dataclass.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@dataclass
class Point:
    x: int
    y: int


@spec(ok=Invariant(lambda s: s.at.x <= 2 and s.at.y == 0))
@dataclass
class Probe:
    at: State[Point] = Point(0, 0)

    def step(self) -> Annotated[None, Action()]:
        if self.at.x < 2:
            self.at = Point(self.at.x + 1, self.at.y)


model = Model(Probe, check_deadlock=False)
