"""One list under two names, changed through one.

Expected:
    model: PASS
"""

from dataclasses import dataclass
from typing import Annotated

from temporal_typing import Action, Invariant, Model, State, spec


@spec(ok=Invariant(lambda s: len(s.xs) <= 2))
@dataclass
class Probe:
    xs: State[list[int]] = ()

    def step(self) -> Annotated[None, Action()]:
        if len(self.xs) < 2:
            ys = self.xs
            ys.append(1)


model = Model(Probe, check_deadlock=False)
