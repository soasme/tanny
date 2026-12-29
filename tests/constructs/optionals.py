"""A value or None.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(ok=Invariant(lambda s: s.owner is None or s.owner == 1))
@dataclass
class Probe:
    owner: State[int | None] = None

    def step(self) -> Annotated[None, Action()]:
        if self.owner is None:
            self.owner = 1
        else:
            self.owner = None


model = Model(Probe, check_deadlock=False)
