"""An action body that calls a Pure method of its own class, with and
without arguments: the method's operator comes before the body (tanny#3).

Expected:
    counted: PASS
    stepped: FAIL invariant small
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, Pure, State, spec


@spec()
@dataclass
class Counted:
    x: State[int] = 0

    def next_value(self) -> Pure[int]:
        return self.x + 1

    def step(self) -> Annotated[None, Action()]:
        self.x = self.next_value()


@spec(small=Invariant(lambda s: s.x < 4))
@dataclass
class Stepped:
    x: State[int] = 0

    def plus(self, k: int) -> Pure[int]:
        return self.x + k

    def step(self) -> Annotated[None, Action()]:
        self.x = self.plus(2)


counted = Model(Counted, state_constraint=lambda s: s.x < 3)
stepped = Model(Stepped, state_constraint=lambda s: s.x < 9)
