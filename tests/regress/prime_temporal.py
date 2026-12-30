"""A temporal operator inside prime is a level error: its translation was one
Manyan could not read, an ERROR internal.

Expected:
    model: ERROR level-error
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Model, Property, State, eventually, prime, spec


@spec(done=Property(lambda s: prime(eventually(s.x == 0))))
@dataclass
class Flip:
    x: State[int] = 0

    def flip(self) -> Annotated[None, Action()]:
        self.x = 1 - self.x


model = Model(Flip)
